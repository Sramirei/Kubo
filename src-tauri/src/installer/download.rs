use super::*;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
fn save(
    output: &mut std::fs::File,
    bytes: &[u8],
    count: &mut u64,
    p: &Package,
    progress: &mut impl FnMut(u64),
) -> Result<(), String> {
    *count += bytes.len() as u64;
    if *count > p.size {
        return Err("La descarga supera el tamaño permitido.".into());
    }
    output.write_all(bytes).map_err(io_error)?;
    progress(*count);
    Ok(())
}
async fn cancelled(cancel: &AtomicBool) {
    while !cancel.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
pub(super) fn download(
    p: &Package,
    target: &Path,
    bundle: Option<&Path>,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let mut output = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(target)
        .map_err(io_error)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        output
            .set_permissions(std::fs::Permissions::from_mode(0o600))
            .map_err(io_error)?;
    }
    let mut count = 0u64;
    if p.bundled {
        let root = bundle.ok_or(
            "Este ejecutable no incluye el componente solicitado. Usa un instalador Kubo completo.",
        )?;
        let rel = archive::relative_path(Path::new(&p.url), "")?;
        let mut input = std::fs::File::open(root.join(rel)).map_err(io_error)?;
        let mut bytes = [0; 65536];
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Err("Instalación cancelada.".into());
            }
            let n = input.read(&mut bytes).map_err(io_error)?;
            if n == 0 {
                break;
            }
            save(&mut output, &bytes[..n], &mut count, p, &mut progress)?;
        }
    } else {
        let url = reqwest::Url::parse(&p.url).map_err(io_error)?;
        if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
            return Err("Origen de descarga no permitido.".into());
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(io_error)?;
        runtime.block_on(async {
   let client=reqwest::Client::builder().https_only(true).connect_timeout(Duration::from_secs(10)).read_timeout(Duration::from_secs(5)).timeout(Duration::from_secs(1800)).redirect(reqwest::redirect::Policy::custom(|attempt|{
    let known=matches!(attempt.url().host_str(),Some("github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com"|"cdn.mysql.com"));
    if attempt.previous().len()>4||attempt.url().scheme()!="https"||!known{attempt.stop()}else{attempt.follow()}
   })).build().map_err(|_|"No se pudo preparar HTTPS.".to_owned())?;
   let request=client.get(url).header(reqwest::header::USER_AGENT,"Kubo-component-installer");
   let mut response=tokio::select!{r=request.send()=>r.map_err(|_|"No se pudo descargar el componente. Comprueba la conexión y reintenta.".to_owned())?,_=cancelled(cancel)=>return Err("Instalación cancelada.".into())};
   if !response.status().is_success(){return Err("El proveedor rechazó la descarga; no se instaló el componente.".into())}
   if response.content_length().is_some_and(|n|n!=p.size){return Err("El tamaño anunciado difiere del catálogo.".into())}
   loop {let bytes=tokio::select!{r=response.chunk()=>r.map_err(|_|"Se interrumpió la descarga; puedes reintentar.".to_owned())?,_=cancelled(cancel)=>return Err("Instalación cancelada.".into())};let Some(bytes)=bytes else{break};save(&mut output,&bytes,&mut count,p,&mut progress)?;}
   Ok::<_,String>(())
  })?;
    }
    output.sync_all().map_err(io_error)?;
    archive::verify(target, p.size, &p.sha256)
}
