use super::image_pipeline::normalize_path_key;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub fn build_single_target(path: &Path, new_name: &str) -> Result<PathBuf, String> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..")
    {
        return Err("Invalid filename".to_string());
    }
    let parent = path
        .parent()
        .ok_or_else(|| "Missing parent directory".to_string())?;
    let has_ext = Path::new(trimmed).extension().is_some();
    let final_name = if has_ext {
        trimmed.to_string()
    } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        format!("{trimmed}.{ext}")
    } else {
        trimmed.to_string()
    };
    Ok(normalize_path_key(&parent.join(final_name)))
}

pub fn build_batch_plan(files: &[PathBuf], prefix: &str) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let trimmed = prefix.trim();
    if trimmed.is_empty() || trimmed.contains('/') || trimmed.contains('\\') || trimmed.contains("..")
    {
        return Err("Invalid batch prefix".to_string());
    }
    let width = files.len().to_string().len().max(3);
    let source_set: HashSet<PathBuf> = files.iter().map(|p| normalize_path_key(p)).collect();
    let mut seen_targets = HashSet::new();
    let mut plan = Vec::with_capacity(files.len());

    for (idx, src) in files.iter().enumerate() {
        let parent = src
            .parent()
            .ok_or_else(|| "Missing parent directory".to_string())?;
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("");
        let name = if ext.is_empty() {
            format!("{trimmed}{:0width$}", idx + 1)
        } else {
            format!("{trimmed}{:0width$}.{ext}", idx + 1)
        };
        let dst = normalize_path_key(&parent.join(name));
        if !seen_targets.insert(dst.clone()) {
            return Err(format!("Duplicate target: {}", dst.display()));
        }
        if dst != normalize_path_key(src) && dst.exists() && !source_set.contains(&dst) {
            return Err(format!("Target already exists: {}", dst.display()));
        }
        plan.push((src.clone(), dst));
    }
    Ok(plan)
}

pub fn execute_two_phase_rename(plan: &[(PathBuf, PathBuf)]) -> Result<(), String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut temps = Vec::with_capacity(plan.len());
    for (idx, (src, dst)) in plan.iter().enumerate() {
        if src == dst {
            temps.push((src.clone(), dst.clone(), false));
            continue;
        }
        let parent = src.parent().ok_or_else(|| "Missing parent".to_string())?;
        let tmp = parent.join(format!(".zview_tmp_{stamp}_{idx}"));
        std::fs::rename(src, &tmp).map_err(|e| e.to_string())?;
        temps.push((tmp, dst.clone(), true));
    }
    for (tmp, dst, moved) in temps {
        if moved {
            std::fs::rename(&tmp, &dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}
