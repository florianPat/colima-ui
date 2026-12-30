use serde::Serialize;
use serde_json::Value;

use crate::commands::engine_resources::parse_size_to_bytes;
use crate::commands::runtime;

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reclaimable {
    pub count: u64,
    pub bytes: u64,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeUsage {
    pub name: String,
    pub bytes: Option<u64>,
    pub containers: u64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskUsage {
    pub containers: Reclaimable,
    pub images: Reclaimable,
    pub build_cache: Reclaimable,
    /// Only what `docker volume prune` removes: anonymous volumes without a container.
    pub anonymous_volumes: Reclaimable,
    pub volumes: Vec<VolumeUsage>,
}

/// The CLI prints every field as a string, counts included.
fn number(value: &Value) -> u64 {
    value.as_u64().or_else(|| value.as_str()?.trim().parse().ok()).unwrap_or(0)
}

fn parse(summary: &str, details: &str) -> Result<DiskUsage, String> {
    let mut usage = DiskUsage::default();

    for row in summary.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok()) {
        let reclaimable = Reclaimable {
            count: number(&row["TotalCount"]).saturating_sub(number(&row["Active"])),
            bytes: row["Reclaimable"].as_str().and_then(parse_size_to_bytes).unwrap_or(0),
        };
        match row["Type"].as_str() {
            Some("Containers") => usage.containers = reclaimable,
            Some("Images") => usage.images = reclaimable,
            Some("Build Cache") => usage.build_cache = reclaimable,
            _ => {}
        }
    }

    let details: Value =
        serde_json::from_str(details).map_err(|e| format!("docker system df -v: {e}"))?;
    for row in details["Volumes"].as_array().into_iter().flatten() {
        let volume = VolumeUsage {
            name: row["Name"].as_str().unwrap_or_default().to_string(),
            bytes: row["Size"].as_str().and_then(parse_size_to_bytes),
            containers: number(&row["Links"]),
        };
        let anonymous = row["Labels"]
            .as_str()
            .unwrap_or_default()
            .split(',')
            .any(|label| label.starts_with("com.docker.volume.anonymous"));
        if anonymous && volume.containers == 0 {
            usage.anonymous_volumes.count += 1;
            usage.anonymous_volumes.bytes += volume.bytes.unwrap_or(0);
        }
        usage.volumes.push(volume);
    }
    Ok(usage)
}

async fn system_df(verbose: bool) -> Result<String, String> {
    let mut args: Vec<String> = ["system", "df", "--format", "json"].map(Into::into).into();
    if verbose {
        args.push("-v".into());
    }
    let output = runtime::run(args, runtime::DEFAULT_TIMEOUT).await?;
    if !output.status.success() {
        return Err(format!("docker system df failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub async fn disk_usage() -> Result<DiskUsage, crate::error::ColimaError> {
    let (summary, details) = tokio::try_join!(system_df(false), system_df(true))?;
    Ok(parse(&summary, &details)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_only_what_each_prune_removes() {
        let summary = r#"{"Active":"19","Reclaimable":"18.46GB (49%)","Size":"37.16GB","TotalCount":"69","Type":"Images"}
{"Active":"2","Reclaimable":"1.063GB (99%)","Size":"1.063GB","TotalCount":"29","Type":"Containers"}
{"Active":"1","Reclaimable":"9GB (71%)","Size":"12.54GB","TotalCount":"3","Type":"Local Volumes"}
{"Active":"0","Reclaimable":"8.474GB","Size":"12.59GB","TotalCount":"779","Type":"Build Cache"}"#;
        let details = r#"{"Volumes":[
            {"Name":"named","Labels":"","Links":"0","Size":"9GB"},
            {"Name":"aaa","Labels":"com.docker.volume.anonymous=","Links":"0","Size":"48.24MB"},
            {"Name":"bbb","Labels":"com.docker.volume.anonymous=","Links":"1","Size":"N/A"}]}"#;

        let usage = parse(summary, details).unwrap();

        assert_eq!(usage.images, Reclaimable { count: 50, bytes: 18_460_000_000 });
        assert_eq!(usage.containers, Reclaimable { count: 27, bytes: 1_063_000_000 });
        assert_eq!(usage.build_cache, Reclaimable { count: 779, bytes: 8_474_000_000 });
        assert_eq!(usage.anonymous_volumes, Reclaimable { count: 1, bytes: 48_240_000 });
        assert_eq!(usage.volumes[2], VolumeUsage { name: "bbb".into(), bytes: None, containers: 1 });
    }
}
