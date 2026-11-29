//! Local IPC client used by the CLI and UI.

use std::io::{Read, Write};

use interprocess::local_socket::prelude::*;
#[cfg(unix)]
use interprocess::local_socket::{GenericFilePath, ToFsName};
#[cfg(windows)]
use interprocess::local_socket::{GenericNamespaced, ToNsName};

use crate::error::{CoreError, CoreResult};
use crate::ipc::{decode_message, encode_message, Request, Response};

/// Endpoint name for the current user (namespaced pipe on Windows, filesystem path on Unix).
pub fn endpoint_name() -> CoreResult<String> {
    #[cfg(windows)]
    {
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into());
        Ok(format!("clipvault-{user}"))
    }
    #[cfg(unix)]
    {
        use crate::{AppPaths, Config};
        let paths = AppPaths::resolve(&Config::default())?;
        std::fs::create_dir_all(&paths.state_dir).map_err(|err| CoreError::Path {
            path: paths.state_dir.clone(),
            message: err.to_string(),
        })?;
        Ok(paths
            .state_dir
            .join("clipvault.sock")
            .to_string_lossy()
            .into_owned())
    }
    #[cfg(not(any(windows, unix)))]
    {
        Err(CoreError::Config("IPC unsupported on this platform".into()))
    }
}

/// Send one request and wait for one response.
pub fn call(req: &Request) -> CoreResult<Response> {
    let mut stream = connect()?;
    let bytes = encode_message(req).map_err(CoreError::Config)?;
    stream
        .write_all(&bytes)
        .map_err(|err| CoreError::Config(err.to_string()))?;
    stream
        .flush()
        .map_err(|err| CoreError::Config(err.to_string()))?;

    let mut buf = vec![0_u8; 4];
    stream
        .read_exact(&mut buf)
        .map_err(|err| CoreError::Config(err.to_string()))?;
    let len = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    buf.resize(4 + len, 0);
    stream
        .read_exact(&mut buf[4..])
        .map_err(|err| CoreError::Config(err.to_string()))?;
    let (resp, _) = decode_message::<Response>(&buf).map_err(CoreError::Config)?;
    Ok(resp)
}

fn connect() -> CoreResult<LocalSocketStream> {
    let name = endpoint_name()?;
    #[cfg(windows)]
    {
        let ns_name = name
            .as_str()
            .to_ns_name::<GenericNamespaced>()
            .map_err(|err| CoreError::Config(err.to_string()))?;
        LocalSocketStream::connect(ns_name)
            .map_err(|err| CoreError::Config(format!("connect named pipe {name}: {err}")))
    }
    #[cfg(unix)]
    {
        let fs_name = name
            .as_str()
            .to_fs_name::<GenericFilePath>()
            .map_err(|err| CoreError::Config(err.to_string()))?;
        LocalSocketStream::connect(fs_name)
            .map_err(|err| CoreError::Config(format!("connect socket {name}: {err}")))
    }
    #[cfg(not(any(windows, unix)))]
    {
        Err(CoreError::Config("IPC unsupported".into()))
    }
}
