use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

use crate::job::Job;
use crate::remote::Side;

fn device(path: &Path) -> Result<u64> {
    Ok(fs::metadata(path).with_context(|| format!("não foi possível ler {}", path.display()))?.dev())
}

pub fn mount_point(path: &Path) -> Result<PathBuf> {
    let dev = device(path)?;
    let mut point = path.to_path_buf();
    while let Some(parent) = point.parent() {
        if device(parent)? != dev {
            break;
        }
        point = parent.to_path_buf();
    }
    Ok(point)
}

pub fn is_mounted(point: &Path) -> Result<bool> {
    match point.parent() {
        None => Ok(true),
        Some(parent) => Ok(device(point)? != device(parent)?),
    }
}

pub fn record(job: &mut Job) -> Result<()> {
    let mut points = Vec::new();
    for (side, path) in [(Side::Source, &job.source), (Side::Destination, &job.destination)] {
        if !job.is_local(side) {
            continue;
        }
        let point = mount_point(path)?;
        if point.parent().is_some() && !points.contains(&point) {
            points.push(point);
        }
    }
    job.mount_points = points;
    Ok(())
}

pub fn ensure_mounted(job: &Job) -> Result<()> {
    for point in &job.mount_points {
        if point.is_dir() && !is_mounted(point)? {
            bail!("ponto de montagem vazio: {} não está montado (disco desconectado?); nada foi copiado", point.display());
        }
    }
    Ok(())
}

pub fn ensure_previous_mounted(job: &Job, previous: &[PathBuf]) -> Result<()> {
    for point in previous {
        let inside =
            [(Side::Source, &job.source), (Side::Destination, &job.destination)].into_iter().any(|(side, path)| job.is_local(side) && path.starts_with(point));
        if inside && !job.mount_points.contains(point) && point.is_dir() && !is_mounted(point)? {
            bail!("{} não está montado (disco desconectado?): monte o disco antes de salvar o job", point.display());
        }
    }
    Ok(())
}
