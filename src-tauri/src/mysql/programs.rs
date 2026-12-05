use super::{db_error, identifier};
use mysql_async::{prelude::Queryable, Conn, Row};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Copy, Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    Function,
    Procedure,
    View,
    Trigger,
    Event,
}

impl Kind {
    fn sql(self) -> &'static str {
        match self {
            Self::Function => "FUNCTION",
            Self::Procedure => "PROCEDURE",
            Self::View => "VIEW",
            Self::Trigger => "TRIGGER",
            Self::Event => "EVENT",
        }
    }

    fn ddl_field(self) -> &'static str {
        match self {
            Self::Function => "Create Function",
            Self::Procedure => "Create Procedure",
            Self::View => "Create View",
            Self::Trigger => "SQL Original Statement",
            Self::Event => "Create Event",
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Object {
    kind: Kind,
    pub(super) name: String,
    pub(super) ddl: String,
    pub(super) sql_mode: String,
    collation: String,
    time_zone: Option<String>,
}

impl Object {
    pub(super) fn is_view(&self) -> bool {
        self.kind == Kind::View
    }

    pub(super) fn is_routine(&self) -> bool {
        matches!(self.kind, Kind::Function | Kind::Procedure)
    }
}

pub(super) async fn collect(conn: &mut Conn, database: &str) -> Result<Vec<Object>, String> {
    let routines: Vec<(String, String)> = conn.exec(
        "SELECT ROUTINE_NAME, ROUTINE_TYPE FROM information_schema.ROUTINES WHERE BINARY ROUTINE_SCHEMA=BINARY ? ORDER BY ROUTINE_NAME", (database,)
    ).await.map_err(db_error)?;
    let views: Vec<String> = conn.exec(
        "SELECT TABLE_NAME FROM information_schema.VIEWS WHERE BINARY TABLE_SCHEMA=BINARY ? ORDER BY TABLE_NAME", (database,)
    ).await.map_err(db_error)?;
    let triggers: Vec<String> = conn.exec(
        "SELECT TRIGGER_NAME FROM information_schema.TRIGGERS WHERE BINARY TRIGGER_SCHEMA=BINARY ? ORDER BY EVENT_OBJECT_TABLE, ACTION_TIMING, EVENT_MANIPULATION, ACTION_ORDER", (database,)
    ).await.map_err(db_error)?;
    let events: Vec<String> = conn.exec(
        "SELECT EVENT_NAME FROM information_schema.EVENTS WHERE BINARY EVENT_SCHEMA=BINARY ? ORDER BY EVENT_NAME", (database,)
    ).await.map_err(db_error)?;
    let names = routines
        .into_iter()
        .map(|(name, kind)| {
            (
                if kind == "FUNCTION" {
                    Kind::Function
                } else {
                    Kind::Procedure
                },
                name,
            )
        })
        .chain(views.into_iter().map(|name| (Kind::View, name)))
        .chain(triggers.into_iter().map(|name| (Kind::Trigger, name)))
        .chain(events.into_iter().map(|name| (Kind::Event, name)));
    let mut all = Vec::new();
    for (kind, name) in names {
        let sql = format!("SHOW CREATE {} {}", kind.sql(), identifier(&name)?);
        let row: Row = conn
            .query_first(sql)
            .await
            .map_err(db_error)?
            .ok_or("Un objeto programable desapareció durante el respaldo.")?;
        let field = |name| row.get_opt::<Option<String>, _>(name)?.ok().flatten();
        let ddl = field(kind.ddl_field()).ok_or("El servidor ocultó la definición de un objeto programable. Comprueba los permisos de respaldo.")?;
        let sql_mode = field("sql_mode").unwrap_or_else(|| "NO_BACKSLASH_ESCAPES".into());
        let collation = field("collation_connection")
            .ok_or("Un objeto programable no informó su cotejamiento.")?;
        let time_zone = field("time_zone").or_else(|| field("Time zone"));
        all.push(Object {
            kind,
            name,
            ddl,
            sql_mode,
            collation,
            time_zone,
        });
    }
    all.sort_by_key(|object| object.kind);
    Ok(all)
}

struct Creation<'a> {
    source: &'a Object,
    sql: String,
}

fn object_error(object: &Object, error: &str) -> String {
    format!("{} {}. {error}", object.kind.sql(), object.name)
}

pub(super) fn validate(objects: &[Object], source: &str) -> Result<(), String> {
    let mut unique = BTreeSet::new();
    for object in objects {
        identifier(&object.name)?;
        if !unique.insert((object.kind, &object.name)) {
            return Err("El respaldo contiene objetos programables duplicados.".into());
        }
        render(object, source, source).map_err(|error| object_error(object, error))?;
    }
    Ok(())
}

pub(super) async fn restore(
    conn: &mut Conn,
    objects: &[Object],
    source: &str,
    target: &str,
) -> Result<(), String> {
    let mut creation = objects
        .iter()
        .map(|object| {
            render(object, source, target)
                .map(|sql| Creation {
                    source: object,
                    sql,
                })
                .map_err(|error| object_error(object, error))
        })
        .collect::<Result<Vec<_>, _>>()?;
    creation.sort_by_key(|object| object.source.kind);
    let (routines, rest) =
        creation.split_at(creation.partition_point(|object| object.source.kind < Kind::View));
    for object in routines {
        create(conn, object).await?;
    }
    let (views, others) =
        rest.split_at(rest.partition_point(|object| object.source.kind == Kind::View));
    let mut waiting = views.iter().collect::<Vec<_>>();
    while !waiting.is_empty() {
        let mut next = Vec::new();
        let mut failure = String::new();
        for object in waiting.iter().copied() {
            match create(conn, object).await {
                Ok(()) => {}
                Err(error) if error.ends_with("(1146).") || error.ends_with("(1305).") => {
                    failure = error;
                    next.push(object);
                }
                Err(error) => return Err(error),
            }
        }
        if next.len() == waiting.len() {
            return Err(failure);
        }
        waiting = next;
    }
    for object in others {
        create(conn, object).await?;
    }
    Ok(())
}

async fn create(conn: &mut Conn, creation: &Creation<'_>) -> Result<(), String> {
    let object = creation.source;
    conn.exec_drop(
        "SET SESSION sql_mode = ?, SESSION collation_connection = ?, SESSION time_zone = ?",
        (
            &object.sql_mode,
            &object.collation,
            object.time_zone.as_deref().unwrap_or("+00:00"),
        ),
    )
    .await
    .map_err(|error| object_error(object, &db_error(error)))?;
    conn.query_drop(&creation.sql)
        .await
        .map_err(|error| object_error(object, &db_error(error)))
}

#[derive(Clone, Debug)]
enum Token<'a> {
    Word(&'a str),
    Quoted(String),
    String,
    Symbol(char),
}

struct Span<'a> {
    token: Token<'a>,
    start: usize,
    end: usize,
}

impl Span<'_> {
    fn is(&self, word: &str) -> bool {
        matches!(self.token, Token::Word(found) if found.eq_ignore_ascii_case(word))
    }

    fn symbol(&self, value: char) -> bool {
        matches!(self.token, Token::Symbol(found) if found == value)
    }

    fn ident(&self) -> Option<&str> {
        match &self.token {
            Token::Word(word) if !word.as_bytes()[0].is_ascii_digit() => Some(word),
            Token::Quoted(word) => Some(word),
            _ => None,
        }
    }
}

fn tokenize<'a>(sql: &'a str, sql_mode: &str) -> Result<Vec<Span<'a>>, &'static str> {
    if sql.contains('\0')
        || !sql_mode.bytes().all(|byte| {
            byte.is_ascii_uppercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b',')
        })
        || sql_mode
            .split(',')
            .any(|mode| matches!(mode, "ORACLE" | "MSSQL" | "MAXDB" | "POSTGRESQL"))
    {
        return Err("El objeto contiene un modo de SQL incompatible con la restauración.");
    }
    let escapes = !sql_mode
        .split(',')
        .any(|mode| mode == "NO_BACKSLASH_ESCAPES");
    let ansi_quotes = sql_mode
        .split(',')
        .any(|mode| mode == "ANSI_QUOTES" || mode == "ANSI");
    let mut cursor = 0;
    let mut output = Vec::new();
    while cursor < sql.len() {
        let tail = &sql[cursor..];
        let first = tail.chars().next().ok_or("SQL inválido.")?;
        if first.is_ascii_whitespace() {
            cursor += first.len_utf8();
            continue;
        }
        if first == '#'
            || tail.strip_prefix("--").is_some_and(|rest| {
                rest.chars()
                    .next()
                    .is_none_or(|ch| ch.is_ascii_whitespace() || ch.is_ascii_control())
            })
        {
            cursor += tail.find('\n').unwrap_or(tail.len());
            continue;
        }
        if tail.starts_with("/*") {
            if tail.starts_with("/*!") || tail.starts_with("/*M!") || tail.starts_with("/*m!") {
                return Err("Los comentarios ejecutables requieren revisión manual.");
            }
            cursor += tail.find("*/").ok_or("Comentario SQL sin cierre.")? + 2;
            continue;
        }
        let (token, length) = if matches!(first, '\'' | '"' | '`') {
            let quoted = first == '`' || first == '"' && ansi_quotes;
            let mut name = String::new();
            let mut chars = tail.char_indices().peekable();
            chars.next();
            let end = loop {
                let (index, ch) = chars
                    .next()
                    .ok_or("Literal o identificador SQL sin cierre.")?;
                if ch == first {
                    if chars.peek().is_some_and(|entry| entry.1 == first) {
                        chars.next();
                    } else {
                        break index + 1;
                    }
                } else if !quoted && escapes && ch == '\\' {
                    chars.next().ok_or("Escape de SQL sin cierre.")?;
                }
                if quoted {
                    name.push(ch);
                }
            };
            (
                if quoted {
                    Token::Quoted(name)
                } else {
                    Token::String
                },
                end,
            )
        } else if first.is_alphanumeric() || matches!(first, '_' | '$') {
            let end = tail
                .find(|ch: char| !ch.is_alphanumeric() && !matches!(ch, '_' | '$'))
                .unwrap_or(tail.len());
            (Token::Word(&tail[..end]), end)
        } else {
            (Token::Symbol(first), first.len_utf8())
        };
        output.push(Span {
            token,
            start: cursor,
            end: cursor + length,
        });
        cursor += length;
    }
    Ok(output)
}

fn word(tokens: &[Span<'_>], index: usize, expected: &str) -> bool {
    tokens.get(index).is_some_and(|token| token.is(expected))
}

fn symbol(tokens: &[Span<'_>], index: usize, expected: char) -> bool {
    tokens
        .get(index)
        .is_some_and(|token| token.symbol(expected))
}

fn after_group(tokens: &[Span<'_>], start: usize) -> Option<usize> {
    if !symbol(tokens, start, '(') {
        return None;
    }
    let mut depth = 1;
    for (index, token) in tokens.iter().enumerate().skip(start + 1) {
        if token.symbol('(') {
            depth += 1;
        }
        if token.symbol(')') {
            depth -= 1;
            if depth == 0 {
                return Some(index + 1);
            }
        }
    }
    None
}

fn routine_body(tokens: &[Span<'_>], next: usize, kind: Kind) -> Option<usize> {
    let mut body = after_group(tokens, next)?;
    if kind == Kind::Function {
        if !word(tokens, body, "RETURNS") {
            return None;
        }
        body += 1;
        while ![
            "DETERMINISTIC",
            "LANGUAGE",
            "CONTAINS",
            "NO",
            "READS",
            "MODIFIES",
            "SQL",
            "COMMENT",
            "RETURN",
            "BEGIN",
        ]
        .iter()
        .any(|keyword| word(tokens, body, keyword))
            && !(word(tokens, body, "NOT") && word(tokens, body + 1, "DETERMINISTIC"))
            && !(symbol(tokens, body + 1, ':') && word(tokens, body + 2, "BEGIN"))
        {
            if body >= tokens.len() || symbol(tokens, body, ';') {
                return None;
            }
            body += 1;
        }
    }
    loop {
        let option_count = match &tokens.get(body)?.token {
            Token::Word(value) => match value.to_ascii_uppercase().as_str() {
                "DETERMINISTIC" => 1,
                "LANGUAGE" | "COMMENT" | "CONTAINS" | "NO" | "NOT" => 2,
                "READS" | "MODIFIES" | "SQL" => 3,
                _ => return Some(body),
            },
            _ => return Some(body),
        };
        if tokens
            .get(body..body + option_count)?
            .iter()
            .any(|token| token.symbol(';'))
        {
            return None;
        }
        body += option_count;
    }
}

fn check_body(tokens: &[Span<'_>], body: usize, kind: Kind) -> Result<(), &'static str> {
    let reserved: &[&str] = &[
        "ALTER",
        "CREATE",
        "DROP",
        "RENAME",
        "TRUNCATE",
        "INSTALL",
        "UNINSTALL",
        "GRANT",
        "REVOKE",
        "KILL",
        "FLUSH",
        "RESET",
        "LOAD",
        "OUTFILE",
        "DUMPFILE",
        "LOAD_FILE",
        "PREPARE",
        "EXECUTE",
        "DEALLOCATE",
        "GLOBAL",
        "PERSIST",
        "PERSIST_ONLY",
    ];
    if tokens
        .iter()
        .skip(body)
        .any(|token| reserved.iter().any(|word| token.is(word)))
    {
        return Err("El objeto contiene SQL dinámico, acceso a archivos u operaciones administrativas que requieren restauración manual.");
    }
    if tokens.get(body).is_none() || tokens.iter().take(body).any(|token| token.symbol(';')) {
        return Err(
            "Falta el cuerpo del objeto programable o hay una sentencia antes de su cuerpo.",
        );
    }
    let initial = if symbol(tokens, body + 1, ':') {
        body + 2
    } else {
        body
    };
    if kind == Kind::View || !word(tokens, initial, "BEGIN") {
        if tokens
            .iter()
            .enumerate()
            .any(|(index, token)| token.symbol(';') && index + 1 != tokens.len())
        {
            return Err("Una definición contiene más de una sentencia de nivel superior.");
        }
        return Ok(());
    }
    let mut stack = vec!["BEGIN"];
    for (index, token) in tokens.iter().enumerate().skip(initial + 1) {
        if token.is("CASE") && !word(tokens, index - 1, "END") {
            stack.push("CASE");
        }
        if token.is("BEGIN")
            && (symbol(tokens, index - 1, ';')
                || symbol(tokens, index - 1, ':')
                || ["THEN", "ELSE", "DO", "LOOP", "BEGIN"]
                    .iter()
                    .any(|word_value| word(tokens, index - 1, word_value)))
        {
            stack.push("BEGIN");
        }
        if token.is("END")
            && !["IF", "LOOP", "WHILE", "REPEAT"]
                .iter()
                .any(|option| word(tokens, index + 1, option))
        {
            let block = stack.pop().ok_or("Bloque SQL sin apertura.")?;
            if word(tokens, index + 1, "CASE") && block != "CASE" {
                return Err("Cierre de CASE sin bloque.");
            }
            if stack.is_empty() {
                let label = (initial != body).then(|| tokens[body].ident()).flatten();
                let mut end = index + 1;
                if label.is_some() && tokens.get(end).and_then(Span::ident) == label {
                    end += 1;
                }
                if symbol(tokens, end, ';') {
                    end += 1;
                }
                if end != tokens.len() {
                    return Err("Hay SQL fuera del bloque del objeto programable.");
                }
                return Ok(());
            }
        }
    }
    Err("El cuerpo del objeto programable tiene un bloque sin cierre.")
}

type Edit = (usize, usize, String);

fn event_header(tokens: &[Span<'_>], start: usize, edits: &mut Vec<Edit>) -> Option<usize> {
    let do_position = (start..tokens.len()).find(|&position| word(tokens, position, "DO"))?;
    let status = (start..do_position)
        .find(|&position| word(tokens, position, "ENABLE") || word(tokens, position, "DISABLE"));
    if let Some(position) = status {
        let end = if word(tokens, position + 1, "ON")
            && (word(tokens, position + 2, "SLAVE") || word(tokens, position + 2, "REPLICA"))
        {
            position + 2
        } else {
            position
        };
        edits.push((tokens[position].start, tokens[end].end, "DISABLE".into()));
    } else {
        let position = (start..do_position)
            .find(|&position| word(tokens, position, "COMMENT"))
            .unwrap_or(do_position);
        edits.push((
            tokens[position].start,
            tokens[position].start,
            "DISABLE ".into(),
        ));
    }
    if let Some(preserve) =
        (start..do_position).find(|&position| word(tokens, position, "PRESERVE"))
    {
        if preserve > start && word(tokens, preserve - 1, "NOT") {
            edits.push((
                tokens[preserve - 1].start,
                tokens[preserve].start,
                String::new(),
            ));
        }
    }
    Some(do_position + 1)
}

fn render(object: &Object, source: &str, target: &str) -> Result<String, &'static str> {
    const HEADER: &str =
        "La definición del objeto no coincide con su tipo, nombre o base de origen.";
    if object.sql_mode.len() > 4096
        || object.collation.len() > 64
        || object
            .time_zone
            .as_ref()
            .is_some_and(|zone| zone.len() > 64)
    {
        return Err(HEADER);
    }
    let tokens = tokenize(&object.ddl, &object.sql_mode)?;
    if !word(&tokens, 0, "CREATE") {
        return Err(HEADER);
    }
    let mut position = 1;
    let mut edits = Vec::new();
    if word(&tokens, position, "ALGORITHM")
        && symbol(&tokens, position + 1, '=')
        && object.kind == Kind::View
    {
        position += 3;
    }
    if word(&tokens, position, "DEFINER") {
        if !symbol(&tokens, position + 1, '=')
            || tokens.get(position + 2).and_then(Span::ident).is_none()
            || !symbol(&tokens, position + 3, '@')
            || tokens.get(position + 4).and_then(Span::ident).is_none()
        {
            return Err(HEADER);
        }
        edits.push((
            tokens[position].start,
            tokens[position + 4].end,
            "DEFINER=CURRENT_USER".into(),
        ));
        position += 5;
    }
    if word(&tokens, position, "SQL")
        && word(&tokens, position + 1, "SECURITY")
        && object.kind == Kind::View
    {
        position += 3;
    }
    if !word(&tokens, position, object.kind.sql()) {
        return Err(HEADER);
    }
    let mut name = position + 1;
    if symbol(&tokens, name + 1, '.') {
        if tokens.get(name).and_then(Span::ident) != Some(source) {
            return Err(HEADER);
        }
        edits.push((
            tokens[name].start,
            tokens[name].end,
            identifier(target).map_err(|_| HEADER)?,
        ));
        name += 2;
    }
    if tokens.get(name).and_then(Span::ident) != Some(object.name.as_str()) {
        return Err(HEADER);
    }

    let body = match object.kind {
        Kind::View => {
            if !word(&tokens, name + 1, "AS") {
                return Err(HEADER);
            }
            name + 2
        }
        Kind::Procedure | Kind::Function => {
            routine_body(&tokens, name + 1, object.kind).ok_or(HEADER)?
        }
        Kind::Event => {
            if !word(&tokens, name + 1, "ON") || !word(&tokens, name + 2, "SCHEDULE") {
                return Err(HEADER);
            }
            event_header(&tokens, name + 3, &mut edits).ok_or(HEADER)?
        }
        Kind::Trigger => {
            let for_each = (name + 2..tokens.len())
                .find(|&index| {
                    word(&tokens, index, "FOR")
                        && word(&tokens, index + 1, "EACH")
                        && word(&tokens, index + 2, "ROW")
                })
                .ok_or(HEADER)?;
            for_each + 3
        }
    };
    check_body(&tokens, body, object.kind)?;

    for index in name + 1..tokens.len().saturating_sub(2) {
        let Some(qualifier) = tokens[index].ident() else {
            continue;
        };
        if !symbol(&tokens, index + 1, '.') || tokens[index + 2].ident().is_none() {
            continue;
        }
        let table_context = [
            "FROM",
            "JOIN",
            "INTO",
            "UPDATE",
            "INSERT",
            "REPLACE",
            "TABLE",
            "REFERENCES",
            "CALL",
            "LOW_PRIORITY",
            "HIGH_PRIORITY",
            "DELAYED",
            "IGNORE",
        ]
        .iter()
        .any(|value| word(&tokens, index - 1, value))
            || object.kind == Kind::Trigger && index < body && word(&tokens, index - 1, "ON");
        let triple = symbol(&tokens, index + 3, '.');
        let qualified_function = symbol(&tokens, index + 3, '(');
        if qualifier.eq_ignore_ascii_case(source) {
            if qualifier != source || !table_context && !triple && !qualified_function {
                return Err("Una referencia al nombre de la base también puede ser un alias SQL. Revísala antes de restaurar.");
            }
            edits.push((
                tokens[index].start,
                tokens[index].end,
                identifier(target).map_err(|_| HEADER)?,
            ));
        } else if (table_context || triple || qualified_function)
            && !(index > 1 && symbol(&tokens, index - 1, '.'))
        {
            return Err("Hay referencias calificadas a otra base de datos. Este objeto requiere restauración manual.");
        }
    }

    edits.sort_by_key(|edit| edit.0);
    let mut sql = String::new();
    let mut cursor = 0;
    for (start, end, replacement) in edits {
        if cursor > start {
            return Err(HEADER);
        }
        sql.push_str(&object.ddl[cursor..start]);
        sql.push_str(&replacement);
        cursor = end;
    }
    sql.push_str(&object.ddl[cursor..]);
    Ok(sql)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(kind: Kind, ddl: &str) -> Object {
        Object {
            kind,
            name: "test".into(),
            ddl: ddl.into(),
            sql_mode: "NO_BACKSLASH_ESCAPES".into(),
            collation: "utf8mb4_general_ci".into(),
            time_zone: None,
        }
    }

    #[test]
    fn relocates_only_identifiers_and_disables_events() {
        let event = program(Kind::Event, "CREATE DEFINER=`qa`@`localhost` EVENT `test` ON SCHEDULE EVERY 1 HOUR DISABLE ON SLAVE DO UPDATE `source`.`t` SET v = 'source.t; ENABLE'");
        let output = render(&event, "source", "my copy").unwrap();
        assert!(output.contains("DEFINER=CURRENT_USER"));
        assert!(output.contains("DISABLE DO UPDATE `my copy`.`t`"));
        assert!(output.contains("'source.t; ENABLE'"));
    }

    #[test]
    fn rejects_ambiguous_and_external_statements_before_restore() {
        for ddl in [
            "CREATE PROCEDURE `test`() BEGIN SELECT 1; END; DELETE FROM other.t;",
            "CREATE PROCEDURE `test`() EXECUTE IMMEDIATE 'DELETE FROM other.t'",
            "CREATE PROCEDURE `test`() INSERT INTO other.t VALUES (1)",
            "CREATE PROCEDURE `test`() SELECT source.val FROM t AS source",
            "CREATE PROCEDURE `test`() SELECT 1 /*! ; DELETE FROM other.t */",
        ] {
            assert!(
                render(&program(Kind::Procedure, ddl), "source", "destination").is_err(),
                "{ddl}"
            );
        }
    }
}
