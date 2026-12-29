//! Minimal filesystem-backed SFTP server handler for integration tests.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use russh_sftp::protocol::{
    Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, Status, StatusCode, Version,
};
use russh_sftp::server::Handler;

#[derive(Clone)]
pub struct FsSftpHandler {
    root: PathBuf,
    dir_handles: HashMap<String, bool>,
}

impl FsSftpHandler {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            dir_handles: HashMap::new(),
        }
    }

    fn resolve(&self, path: &str) -> Result<PathBuf, StatusCode> {
        let trimmed = path.trim_start_matches("./");
        let mut out = self.root.clone();
        for comp in Path::new(trimmed).components() {
            match comp {
                Component::Normal(seg) => out.push(seg),
                Component::ParentDir => {
                    out.pop();
                }
                Component::RootDir | Component::CurDir => {}
                _ => return Err(StatusCode::Failure),
            }
        }
        if !out.starts_with(&self.root) {
            return Err(StatusCode::PermissionDenied);
        }
        Ok(out)
    }
}

impl Handler for FsSftpHandler {
    type Error = StatusCode;

    fn unimplemented(&self) -> Self::Error {
        StatusCode::OpUnsupported
    }

    async fn init(
        &mut self,
        _version: u32,
        _extensions: HashMap<String, String>,
    ) -> Result<Version, Self::Error> {
        Ok(Version::new())
    }

    async fn realpath(&mut self, id: u32, path: String) -> Result<Name, Self::Error> {
        let resolved = self.resolve(&path)?;
        let display = resolved
            .strip_prefix(&self.root)
            .ok()
            .and_then(|p| p.to_str())
            .map(|p| format!("/{p}"))
            .unwrap_or_else(|| "/".into());
        Ok(Name {
            id,
            files: vec![File::new(display, FileAttributes::default())],
        })
    }

    async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, Self::Error> {
        let resolved = self.resolve(&path)?;
        if !resolved.is_dir() {
            return Err(StatusCode::Failure);
        }
        let handle = format!("dir:{}", resolved.to_string_lossy());
        self.dir_handles.insert(handle.clone(), false);
        Ok(Handle { id, handle })
    }

    async fn readdir(&mut self, id: u32, handle: String) -> Result<Name, Self::Error> {
        if self.dir_handles.get(&handle).copied().unwrap_or(true) {
            return Err(StatusCode::Eof);
        }
        let path = handle.strip_prefix("dir:").unwrap_or(&handle);
        let resolved = PathBuf::from(path);
        let mut files = Vec::new();
        for entry in std::fs::read_dir(resolved).map_err(|_| StatusCode::Failure)? {
            let entry = entry.map_err(|_| StatusCode::Failure)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let meta = entry.metadata().map_err(|_| StatusCode::Failure)?;
            let mut attrs = FileAttributes {
                size: Some(meta.len()),
                ..Default::default()
            };
            #[cfg(unix)]
            {
                attrs.permissions = Some(meta.permissions().mode());
            }
            if meta.is_dir() {
                attrs.set_dir(true);
            } else {
                attrs.set_regular(true);
            }
            files.push(File::new(name, attrs));
        }
        self.dir_handles.insert(handle, true);
        if files.is_empty() {
            return Err(StatusCode::Eof);
        }
        Ok(Name { id, files })
    }

    async fn open(
        &mut self,
        id: u32,
        filename: String,
        pflags: OpenFlags,
        _attrs: FileAttributes,
    ) -> Result<Handle, Self::Error> {
        let path = self.resolve(&filename)?;
        if pflags.contains(OpenFlags::CREATE) {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|_| StatusCode::Failure)?;
            }
            if !path.exists() {
                std::fs::write(&path, []).map_err(|_| StatusCode::Failure)?;
            }
        }
        if pflags.contains(OpenFlags::TRUNCATE) {
            std::fs::write(&path, []).map_err(|_| StatusCode::Failure)?;
        }
        if !path.is_file() {
            return Err(StatusCode::Failure);
        }
        Ok(Handle {
            id,
            handle: path.to_string_lossy().into_owned(),
        })
    }

    async fn read(
        &mut self,
        id: u32,
        handle: String,
        offset: u64,
        len: u32,
    ) -> Result<Data, Self::Error> {
        let data = std::fs::read(&handle).map_err(|_| StatusCode::Failure)?;
        let start = offset as usize;
        if start >= data.len() {
            return Err(StatusCode::Eof);
        }
        let end = (start + len as usize).min(data.len());
        Ok(Data {
            id,
            data: data[start..end].to_vec(),
        })
    }

    async fn write(
        &mut self,
        id: u32,
        handle: String,
        offset: u64,
        data: Vec<u8>,
    ) -> Result<Status, Self::Error> {
        let mut existing = std::fs::read(&handle).map_err(|_| StatusCode::Failure)?;
        let start = offset as usize;
        if start > existing.len() {
            existing.resize(start, 0);
        }
        let end = start + data.len();
        if end > existing.len() {
            existing.resize(end, 0);
        }
        existing[start..end].copy_from_slice(&data);
        std::fs::write(&handle, &existing).map_err(|_| StatusCode::Failure)?;
        Ok(status_ok(id))
    }

    async fn close(&mut self, id: u32, _handle: String) -> Result<Status, Self::Error> {
        Ok(status_ok(id))
    }

    async fn mkdir(
        &mut self,
        id: u32,
        path: String,
        _attrs: FileAttributes,
    ) -> Result<Status, Self::Error> {
        std::fs::create_dir_all(self.resolve(&path)?).map_err(|_| StatusCode::Failure)?;
        Ok(status_ok(id))
    }

    async fn remove(&mut self, id: u32, filename: String) -> Result<Status, Self::Error> {
        let path = self.resolve(&filename)?;
        if path.is_dir() {
            std::fs::remove_dir_all(path).map_err(|_| StatusCode::Failure)?;
        } else {
            std::fs::remove_file(path).map_err(|_| StatusCode::Failure)?;
        }
        Ok(status_ok(id))
    }

    async fn rmdir(&mut self, id: u32, path: String) -> Result<Status, Self::Error> {
        std::fs::remove_dir(self.resolve(&path)?).map_err(|_| StatusCode::Failure)?;
        Ok(status_ok(id))
    }

    async fn rename(
        &mut self,
        id: u32,
        oldpath: String,
        newpath: String,
    ) -> Result<Status, Self::Error> {
        let from = self.resolve(&oldpath)?;
        let to = self.resolve(&newpath)?;
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent).map_err(|_| StatusCode::Failure)?;
        }
        std::fs::rename(from, to).map_err(|_| StatusCode::Failure)?;
        Ok(status_ok(id))
    }

    async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        self.lstat(id, path).await
    }

    async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        let resolved = self.resolve(&path)?;
        let meta = std::fs::metadata(resolved).map_err(|_| StatusCode::Failure)?;
        let mut attrs = FileAttributes {
            size: Some(meta.len()),
            ..Default::default()
        };
        #[cfg(unix)]
        {
            attrs.permissions = Some(meta.permissions().mode());
        }
        if meta.is_dir() {
            attrs.set_dir(true);
        } else {
            attrs.set_regular(true);
        }
        Ok(Attrs { id, attrs })
    }
}

fn status_ok(id: u32) -> Status {
    Status {
        id,
        status_code: StatusCode::Ok,
        error_message: "OK".into(),
        language_tag: "en-US".into(),
    }
}
