//! No administrative password is retained by the supervisor or registry.
use super::*;
use mysql_async::{prelude::Queryable, OptsBuilder, Pool};
use std::time::{Duration, Instant};
fn options(socket_path: &Path, password: &str) -> OptsBuilder {
    OptsBuilder::default()
        .socket(Some(socket_path.to_string_lossy().into_owned()))
        .prefer_socket(true)
        .user(Some("root"))
        .pass(Some(password))
}
pub(super) fn setup(
    root: &Path,
    c: &Config,
    password: &str,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<(), String> {
    let sock = socket(root, &c.id)?.join("mysql.sock");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(error)?;
    runtime.block_on(async {
      let work=async {
        let deadline = Instant::now() + Duration::from_secs(25);
        let (pool, mut conn) = loop {
            if cancel.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("Preparación MySQL cancelada.".into());
            }
            let pool = Pool::new(options(&sock, ""));
            match tokio::time::timeout(Duration::from_secs(1), pool.get_conn()).await {
                Ok(Ok(conn)) => break (pool, conn),
                _ => {
                    let _ = tokio::time::timeout(Duration::from_secs(1),pool.disconnect()).await;
                    if Instant::now() > deadline {
                        return Err("MySQL no completó el arranque privado de preparación.".into());
                    }
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        };
        let data: Option<String> = conn
            .query_first("SELECT @@datadir")
            .await
            .map_err(|_| "No se verificó la identidad de MySQL propio.")?;
        if data.as_deref().map(Path::new) != Some(root.join(&c.id).join("data").as_path()) {
            // MySQL appends a trailing slash; compare canonical directories rather than text.
            if !same_directory(data.as_deref(), &root.join(&c.id).join("data"))
            {
                return Err("El socket no pertenece al datadir propio.".into());
            }
        }
        conn.query_drop("SET SESSION sql_mode = 'NO_BACKSLASH_ESCAPES'")
            .await
            .map_err(|_| "No se pudo preparar la contraseña MySQL.")?;
        let quoted = password.replace('\'', "''");
        conn.query_drop(format!(
            "CREATE USER 'root'@'127.0.0.1' IDENTIFIED BY '{quoted}'"
        ))
        .await
        .map_err(|_| "No se pudo configurar el usuario TCP de MySQL.")?;
        conn.query_drop("GRANT ALL PRIVILEGES ON *.* TO 'root'@'127.0.0.1' WITH GRANT OPTION")
            .await
            .map_err(|_| "No se pudieron configurar los permisos MySQL.")?;
        conn.query_drop(format!(
            "ALTER USER 'root'@'localhost' IDENTIFIED BY '{quoted}'"
        ))
        .await
        .map_err(|_| "No se pudo establecer la contraseña administrativa MySQL.")?;
        drop(conn);
        let _ = tokio::time::timeout(Duration::from_secs(1),pool.disconnect()).await;
        Ok(())
      };
      let work=tokio::time::timeout(Duration::from_secs(40),work);
      tokio::pin!(work);
      loop {tokio::select! {
        result=&mut work=>return result.map_err(|_|"MySQL agotó el tiempo de preparación.".to_string())?,
        _=tokio::time::sleep(Duration::from_millis(50))=>{
          if cancel.load(std::sync::atomic::Ordering::SeqCst){return Err("Preparación MySQL cancelada.".into());}
        }
      }}
    })
}
pub(super) fn health(root: &Path, c: &Config) -> Result<bool, String> {
    #[cfg(unix)]
    {
        use std::io::Read;
        let path = socket(root, &c.id)?.join("mysql.sock");
        let Ok(mut stream) = std::os::unix::net::UnixStream::connect(path) else {
            return Ok(false);
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(400)));
        let mut header = [0; 4];
        if stream.read_exact(&mut header).is_err() {
            return Ok(false);
        }
        let len = header[0] as usize | ((header[1] as usize) << 8) | ((header[2] as usize) << 16);
        if !(2..=4096).contains(&len) || header[3] != 0 {
            return Ok(false);
        }
        let mut bytes = vec![0; len];
        if stream.read_exact(&mut bytes).is_err() || bytes[0] != 10 {
            return Ok(false);
        }
        let Some(end) = bytes[1..].iter().position(|b| *b == 0) else {
            return Ok(false);
        };
        Ok(String::from_utf8_lossy(&bytes[1..1 + end]).starts_with(&format!("{}.", c.major)))
    }
    #[cfg(not(unix))]
    {
        let _ = (root, c);
        Err("MySQL propio requiere supervisor Unix en esta entrega.".into())
    }
}
pub(crate) fn verify_admin(root: &Path, c: &Config, password: &str) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(error)?;
    runtime.block_on(async {
        let pool = Pool::new(
            OptsBuilder::default()
                .ip_or_hostname("127.0.0.1")
                .tcp_port(c.port)
                .prefer_socket(false)
                .user(Some("root"))
                .pass(Some(password)),
        );
        let result = tokio::time::timeout(Duration::from_secs(5), async {
            let mut conn = pool.get_conn().await?;
            let data: Option<String> = conn.query_first("SELECT @@datadir").await?;
            Ok::<_, mysql_async::Error>(data)
        })
        .await;
        let _ = tokio::time::timeout(Duration::from_secs(1), pool.disconnect()).await;
        match result {
            Ok(Ok(Some(data))) if same_directory(Some(&data), &root.join(&c.id).join("data")) => {
                Ok(())
            }
            _ => Err("No se pudo verificar MySQL con las credenciales elegidas.".into()),
        }
    })
}

fn same_directory(actual: Option<&str>, expected: &Path) -> bool {
    match (
        actual.and_then(|p| std::fs::canonicalize(p).ok()),
        std::fs::canonicalize(expected).ok(),
    ) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_datadirs_do_not_prove_identity() {
        assert!(!same_directory(
            Some("/nonexistent/kubo-actual"),
            Path::new("/nonexistent/kubo-expected")
        ));
    }
}
