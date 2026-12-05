//! Local project register (R03). Kubo stores references; it never changes or deletes
//! project files, and it does not run the start command.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const MAX_PROJECTS: usize = 200;
const MAX_FILE: u64 = 512 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    /// Declared by the user; detection is reported separately.
    #[serde(default)]
    pub technology: String,
    pub start_command: String,
    pub notes: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    #[serde(flatten)]
    pub project: Project,
    pub technologies: Vec<&'static str>,
    pub available: bool,
}

fn error(_: impl std::fmt::Display) -> String {
    "No se pudo leer o guardar el registro de proyectos.".into()
}

fn load(file: &Path) -> Result<Vec<Project>, String> {
    match fs::symlink_metadata(file) {
        Err(failure) if failure.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(failure) => Err(error(failure)),
        Ok(data) if !data.is_file() || data.len() > MAX_FILE => {
            Err("El registro de proyectos no es un archivo válido.".into())
        }
        Ok(_) => serde_json::from_slice(&fs::read(file).map_err(error)?).map_err(error),
    }
}

fn store(file: &Path, projects: &[Project]) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(projects).map_err(error)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err("El registro de proyectos está lleno.".into());
    }
    let folder = file.parent().ok_or("Ruta de registro inválida.")?;
    fs::create_dir_all(folder).map_err(error)?;
    let mut temporary = tempfile::NamedTempFile::new_in(folder).map_err(error)?;
    temporary.write_all(&bytes).map_err(error)?;
    temporary.as_file().sync_all().map_err(error)?;
    temporary.persist(file).map_err(error)?;
    Ok(())
}

/// Reads only the presence of well-known manifest files; contents are never opened.
fn technologies(folder: &Path) -> Vec<&'static str> {
    const MARKERS: [(&str, &str); 12] = [
        ("artisan", "Laravel"),
        ("wp-config.php", "WordPress"),
        ("composer.json", "PHP"),
        ("index.php", "PHP"),
        ("public/index.php", "PHP"),
        ("package.json", "Node.js"),
        ("pyproject.toml", "Python"),
        ("requirements.txt", "Python"),
        ("Cargo.toml", "Rust"),
        ("pom.xml", "Java"),
        ("go.mod", "Go"),
        ("index.html", "HTML"),
    ];
    let mut found = Vec::new();
    for (file, technology) in MARKERS {
        if folder.join(file).is_file() && !found.contains(&technology) {
            found.push(technology);
        }
    }
    found
}

fn view(project: Project) -> ProjectView {
    let folder = PathBuf::from(&project.path);
    let available = folder.is_dir();
    ProjectView {
        technologies: if available {
            technologies(&folder)
        } else {
            Vec::new()
        },
        available,
        project,
    }
}

pub fn list(file: &Path) -> Result<Vec<ProjectView>, String> {
    Ok(load(file)?.into_iter().map(view).collect())
}

pub fn save(file: &Path, mut input: Project) -> Result<Vec<ProjectView>, String> {
    input.name = input.name.trim().to_owned();
    if input.name.is_empty()
        || input.name.len() > 100
        || input.technology.len() > 100
        || input.start_command.len() > 1000
        || input.notes.len() > 2000
        || input.start_command.contains(['\0', '\n', '\r'])
        || input.notes.contains('\0')
    {
        return Err("Revisa el nombre, el comando (una línea) y las notas.".into());
    }
    let path = Path::new(&input.path);
    if !path.is_absolute() || !path.is_dir() {
        return Err("Selecciona una carpeta existente con ruta completa.".into());
    }
    input.path = path
        .canonicalize()
        .map_err(error)?
        .to_str()
        .ok_or("La ruta debe ser texto UTF-8.")?
        .to_owned();
    let mut projects = load(file)?;
    if projects
        .iter()
        .any(|other| other.id != input.id && other.path == input.path)
    {
        return Err("Esa carpeta ya está registrada.".into());
    }
    if input.id.is_empty() {
        if projects.len() >= MAX_PROJECTS {
            return Err("El registro admite hasta 200 proyectos.".into());
        }
        let mut random = [0; 8];
        getrandom::fill(&mut random).map_err(error)?;
        input.id = random.iter().map(|byte| format!("{byte:02x}")).collect();
        projects.push(input);
    } else {
        let current = projects
            .iter_mut()
            .find(|other| other.id == input.id)
            .ok_or("El proyecto ya no está registrado.")?;
        *current = input;
    }
    store(file, &projects)?;
    Ok(projects.into_iter().map(view).collect())
}

/// Removes the reference only; the folder stays untouched.
pub fn remove(file: &Path, id: &str) -> Result<Vec<ProjectView>, String> {
    let mut projects = load(file)?;
    projects.retain(|project| project.id != id);
    store(file, &projects)?;
    Ok(projects.into_iter().map(view).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(path: &Path) -> Project {
        Project {
            id: String::new(),
            name: " Tienda ".into(),
            path: path.to_str().unwrap().into(),
            technology: String::new(),
            start_command: "npm run dev".into(),
            notes: String::new(),
        }
    }

    #[test]
    fn registers_detects_updates_and_removes_without_touching_files() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("shop");
        fs::create_dir_all(&project).unwrap();
        fs::write(project.join("composer.json"), "{}").unwrap();
        fs::write(project.join("package.json"), "{}").unwrap();
        let file = temp.path().join("config/projects.json");
        let saved = save(&file, input(&project)).unwrap();
        assert_eq!(saved[0].project.name, "Tienda");
        assert_eq!(saved[0].technologies, ["PHP", "Node.js"]);
        assert!(save(&file, input(&project)).is_err());
        let mut changed = saved[0].project.clone();
        changed.notes = "local".into();
        assert_eq!(save(&file, changed).unwrap()[0].project.notes, "local");
        assert!(remove(&file, &saved[0].project.id).unwrap().is_empty());
        assert!(project.join("composer.json").is_file());
    }

    #[test]
    fn rejects_missing_folders_and_multiline_commands() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("projects.json");
        assert!(save(&file, input(&temp.path().join("missing"))).is_err());
        let mut bad = input(temp.path());
        bad.start_command = "a\nb".into();
        assert!(save(&file, bad).is_err());
        assert!(list(&file).unwrap().is_empty());
    }
}
