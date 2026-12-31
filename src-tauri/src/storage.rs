use std::path::{Path, PathBuf};
use tauri::Manager;

#[derive(Clone, serde::Serialize)]
pub struct Storage {
    pub directory: PathBuf,
    pub portable: bool,
}

fn portable_directory(executable: &Path) -> std::io::Result<Option<PathBuf>> {
    let Some(parent) = executable.parent() else {
        return Ok(None);
    };
    let directory = parent.join("OfficeReaderData");
    if directory.try_exists()? {
        if !directory.is_dir() {
            return Err(std::io::Error::other("OfficeReaderData 必须是文件夹"));
        }
        return Ok(Some(directory));
    }
    Ok(None)
}

impl Storage {
    pub fn locate(app: &tauri::App) -> Result<Self, Box<dyn std::error::Error>> {
        // Both the Windows launcher and AppImage run the inner binary elsewhere.
        let outer = if cfg!(windows) {
            "OFFICE_READER_PORTABLE_PATH"
        } else {
            "APPIMAGE"
        };
        let path = std::env::var_os(outer)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or(std::env::current_exe()?);
        if let Some(directory) = portable_directory(&path)? {
            return Ok(Self {
                directory,
                portable: true,
            });
        }
        let directory = app.path().app_data_dir()?;
        std::fs::create_dir_all(&directory)?;
        Ok(Self {
            directory,
            portable: false,
        })
    }
}

#[tauri::command]
pub fn storage_info(storage: tauri::State<'_, Storage>) -> Storage {
    storage.inner().clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_is_opt_in_and_relative_to_launcher() {
        let root = std::env::temp_dir().join(format!("reader-storage-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let exe = root.join("OfficeReader.exe");
        assert_eq!(portable_directory(&exe).unwrap(), None);
        let data = root.join("OfficeReaderData");
        std::fs::create_dir(&data).unwrap();
        assert_eq!(portable_directory(&exe).unwrap(), Some(data.clone()));
        std::fs::remove_dir(data).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
