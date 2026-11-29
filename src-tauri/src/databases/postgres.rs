use super::*;
use futures_util::TryStreamExt;
use tokio_postgres::types::ToSql;

pub(super) async fn catalog(client: &Client) -> Result<Vec<TableInfo>, String> {
    let rows = client.query("SELECT n.nspname,c.relname,c.relkind::text FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE c.relkind IN ('r','p','v','m') AND n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg_toast%' ORDER BY n.nspname,c.relname LIMIT 2001", &[]).await.map_err(db_error)?;
    if rows.len() > 2000 {
        return Err("Hay más de 2000 objetos. Usa una conexión con un esquema más acotado; todavía no se pagina este listado.".into());
    }
    Ok(rows
        .into_iter()
        .map(|r| TableInfo {
            schema: r.get(0),
            name: r.get(1),
            kind: r.get(2),
        })
        .collect())
}

async fn relation(client: &Client, table: &TableRef) -> Result<(u32, String), String> {
    let row = client.query_opt("SELECT c.oid,c.relkind::text FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid=c.relnamespace WHERE n.nspname=$1 AND c.relname=$2 AND c.relkind IN ('r','p','v','m') AND n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg_toast%'", &[&table.schema,&table.name]).await.map_err(db_error)?;
    row.map(|r| (r.get(0), r.get(1)))
        .ok_or_else(|| "La tabla ya no está disponible. Actualiza el listado.".into())
}

pub(super) async fn describe(client: &Client, table: &TableRef) -> Result<Vec<ColumnInfo>, String> {
    let (oid, _) = relation(client, table).await?;
    let rows = client.query("SELECT a.attname,pg_catalog.format_type(a.atttypid,a.atttypmod),NOT a.attnotnull,pg_get_expr(d.adbin,d.adrelid),EXISTS(SELECT 1 FROM pg_index i WHERE i.indrelid=a.attrelid AND i.indisprimary AND a.attnum=ANY(i.indkey)),(a.attgenerated<>'' OR a.attidentity='a'),quote_ident(tn.nspname)||'.'||quote_ident(t.typname) FROM pg_attribute a JOIN pg_type t ON t.oid=a.atttypid JOIN pg_namespace tn ON tn.oid=t.typnamespace LEFT JOIN pg_attrdef d ON d.adrelid=a.attrelid AND d.adnum=a.attnum WHERE a.attrelid=$1 AND a.attnum>0 AND NOT a.attisdropped ORDER BY a.attnum", &[&oid]).await.map_err(db_error)?;
    if rows.len() > 200 {
        return Err("Esta tabla tiene más de 200 columnas. Consúltala desde SQL seleccionando las columnas que necesitas.".into());
    }
    Ok(rows
        .into_iter()
        .map(|r| ColumnInfo {
            name: r.get(0),
            data_type: r.get(1),
            nullable: r.get(2),
            default_value: r.get(3),
            primary_key: r.get(4),
            generated: r.get(5),
            type_sql: r.get(6),
        })
        .collect())
}

pub(super) async fn read(client: &Client, input: ReadInput) -> Result<DataPage, String> {
    if input.offset > 1_000_000 || input.filter.len() > 500 {
        return Err(
            "El filtro o desplazamiento supera el límite. Usa SQL para esta consulta.".into(),
        );
    }
    let (_, kind) = relation(client, &input.table).await?;
    let columns = describe(client, &input.table).await?;
    if columns.is_empty() {
        return Ok(DataPage {
            columns,
            rows: vec![],
            offset: input.offset,
            has_more: false,
            editable: false,
        });
    }
    let ordinary = matches!(kind.as_str(), "r" | "p");
    let editable = ordinary && columns.iter().any(|c| c.primary_key);
    let projection = columns
        .iter()
        .map(|c| {
            let q = quote_ident(&c.name);
            format!("left(t.{q}::text,4096),octet_length(t.{q}::text)>4096")
        })
        .collect::<Vec<_>>()
        .join(",");
    let identity = if ordinary {
        "t.tableoid::text,t.ctid::text,t.xmin::text"
    } else {
        "NULL::text,NULL::text,NULL::text"
    };
    let sort = input
        .sort
        .as_ref()
        .and_then(|name| columns.iter().find(|c| c.name == *name))
        .or_else(|| columns.iter().find(|c| c.primary_key));
    if input.sort.is_some() && sort.map(|c| &c.name) != input.sort.as_ref() {
        return Err("La columna de ordenación ya no existe.".into());
    }
    let mut ordering = Vec::new();
    if let Some(column) = sort {
        ordering.push(format!(
            "t.{} {} NULLS LAST",
            quote_ident(&column.name),
            if input.descending { "DESC" } else { "ASC" }
        ));
    }
    for column in columns.iter().filter(|c| c.primary_key) {
        if sort.is_none_or(|selected| selected.name != column.name) {
            ordering.push(format!("t.{} ASC", quote_ident(&column.name)));
        }
    }
    if ordinary {
        ordering.push("t.tableoid ASC".into());
        ordering.push("t.ctid ASC".into());
    } else {
        ordering.push("row_to_json(t)::text COLLATE \"C\" ASC".into());
    }
    let order = format!(" ORDER BY {}", ordering.join(","));
    let filter = if input.filter.is_empty() {
        String::new()
    } else {
        format!(
            " WHERE {}",
            columns
                .iter()
                .map(|c| format!("t.{}::text ILIKE $1 ESCAPE ''", quote_ident(&c.name)))
                .collect::<Vec<_>>()
                .join(" OR ")
        )
    };
    let limit = if columns.len() > 40 { 5 } else { 100 };
    let sql = format!(
        "SELECT {projection},{identity} FROM {} t{filter}{order} LIMIT {} OFFSET {}",
        qualified(&input.table),
        limit + 1,
        input.offset
    );
    let pattern = format!("%{}%", input.filter);
    let params: Vec<&(dyn ToSql + Sync)> = if input.filter.is_empty() {
        vec![]
    } else {
        vec![&pattern]
    };
    let records = client.query_raw(&sql, params).await.map_err(db_error)?;
    futures_util::pin_mut!(records);
    let mut rows = vec![];
    let mut bytes = 0;
    let mut has_more = false;
    while let Some(record) = records.try_next().await.map_err(db_error)? {
        if rows.len() >= limit {
            has_more = true;
            break;
        }
        let cells = columns
            .iter()
            .enumerate()
            .map(|(i, _)| Cell {
                value: record.get(i * 2),
                truncated: record.get::<_, Option<bool>>(i * 2 + 1).unwrap_or(false),
            })
            .collect::<Vec<_>>();
        let size: usize = cells
            .iter()
            .map(|c| c.value.as_ref().map_or(4, |v| v.len()) + 16)
            .sum();
        if bytes + size > 1_048_576 {
            if rows.is_empty() {
                return Err("Una fila supera el tamaño de vista previa. Selecciona menos columnas desde SQL.".into());
            }
            has_more = true;
            break;
        }
        bytes += size;
        let index = columns.len() * 2;
        let identity = if editable {
            Some(RowIdentity {
                tableoid: record.get(index),
                ctid: record.get(index + 1),
                xmin: record.get(index + 2),
            })
        } else {
            None
        };
        rows.push(DataRow { cells, identity });
    }
    Ok(DataPage {
        columns,
        rows,
        offset: input.offset,
        has_more,
        editable,
    })
}

pub(super) async fn mutate(client: &Client, input: MutationInput) -> Result<u64, String> {
    let (_, kind) = relation(client, &input.table).await?;
    if !matches!(kind.as_str(), "r" | "p") {
        return Err("Edita las vistas desde SQL según sus permisos.".into());
    }
    let columns = describe(client, &input.table).await?;
    let insert = matches!(input.action, MutationAction::Insert);
    if !insert && !columns.iter().any(|c| c.primary_key) {
        return Err(
            "Esta tabla no tiene clave primaria. Usa SQL para una modificación explícita.".into(),
        );
    }
    if input.values.len() > 200 || input.values.values().flatten().any(|v| v.len() > 65536) {
        return Err(
            "El registro supera los límites del editor visual. Usa SQL para esta operación.".into(),
        );
    }
    for name in input.values.keys() {
        if !columns.iter().any(|c| c.name == *name && !c.generated) {
            return Err("La columna ya no existe o su valor lo genera PostgreSQL.".into());
        }
    }
    let mut values: Vec<Option<String>> = vec![];
    let mut parts = vec![];
    let mut names = vec![];
    for (name, value) in &input.values {
        let column = columns
            .iter()
            .find(|c| &c.name == name)
            .ok_or("Columna no disponible")?;
        values.push(value.clone());
        names.push(quote_ident(name));
        let expr = format!("${}::text::{}", values.len(), column.type_sql);
        parts.push(if insert {
            expr
        } else {
            format!("{}={expr}", quote_ident(name))
        });
    }
    let table = qualified(&input.table);
    let sql = match input.action {
        MutationAction::Insert => {
            if values.is_empty() {
                format!("INSERT INTO {table} DEFAULT VALUES")
            } else {
                format!(
                    "INSERT INTO {table} ({}) VALUES ({})",
                    names.join(","),
                    parts.join(",")
                )
            }
        }
        MutationAction::Update | MutationAction::Delete => {
            let identity = input.identity.ok_or("Selecciona un registro válido")?;
            values.extend([
                Some(identity.tableoid),
                Some(identity.ctid),
                Some(identity.xmin),
            ]);
            let n = values.len();
            let clause = format!(
                "tableoid=${}::text::oid AND ctid=${}::text::tid AND xmin=${}::text::xid",
                n - 2,
                n - 1,
                n
            );
            if matches!(input.action, MutationAction::Delete) {
                format!("DELETE FROM {table} WHERE {clause}")
            } else {
                if parts.is_empty() {
                    return Err("No hay cambios para guardar.".into());
                }
                format!("UPDATE {table} SET {} WHERE {clause}", parts.join(","))
            }
        }
    };
    let params = values
        .iter()
        .map(|v| v as &(dyn ToSql + Sync))
        .collect::<Vec<_>>();
    client.batch_execute("BEGIN").await.map_err(db_error)?;
    let result = client.execute(&sql, &params).await;
    match result {
        Ok(1) => {
            client.batch_execute("COMMIT").await.map_err(db_error)?;
            Ok(1)
        }
        Ok(_) => {
            let _ = client.batch_execute("ROLLBACK").await;
            Err("El registro cambió o fue eliminado por otra conexión. Actualiza antes de editarlo.".into())
        }
        Err(e) => {
            let _ = client.batch_execute("ROLLBACK").await;
            Err(db_error(e))
        }
    }
}
