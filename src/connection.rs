use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::hostkey;
use crate::job::Job;
use crate::remote::{self, Protocol, Remote, Side};

pub fn test(job: &Job) -> Result<String> {
    let Some(remote) = &job.remote else {
        bail!("job sem lado remoto: não há conexão para testar");
    };
    let path = match remote.side {
        Side::Source => &job.source,
        Side::Destination => &job.destination,
    };
    let label = remote.label(path);
    if remote.protocol == Protocol::Ssh {
        if hostkey::check(remote)?.is_some() {
            bail!("chave do host ainda não confirmada\nconfira e confirme com:\nrsync-tui trust-host {label}");
        }
        login(remote)?;
    }
    remote::check_dir(remote, path)?;
    Ok(format!("conexão ok: {label}"))
}

fn login(remote: &Remote) -> Result<()> {
    let output = Command::new("ssh")
        .args(remote.ssh_options())
        .args(["-o", "StrictHostKeyChecking=yes"])
        .arg(remote.destination())
        .arg("true")
        .output()
        .context("não foi possível executar ssh (está instalado?)")?;
    if output.status.code() != Some(255) {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("Permission denied") {
        bail!("acesso negado pelo SSH: a chave não foi aceita\ninstale sua chave no host com:\n{}", copy_id_command(remote));
    }
    bail!("{}", remote::explain(&stderr).unwrap_or_else(|| remote::last_line(&stderr)));
}

fn copy_id_command(remote: &Remote) -> String {
    let mut command = "ssh-copy-id".to_string();
    if let Some(identity) = &remote.identity {
        let public = format!("{}.pub", identity.display());
        command.push_str(&format!(" -i '{}'", public.replace('\'', "'\\''")));
    }
    if let Some(port) = remote.port {
        command.push_str(&format!(" -p {port}"));
    }
    format!("{command} {}", remote.destination())
}
