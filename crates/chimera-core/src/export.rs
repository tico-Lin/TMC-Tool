//! Unified JSON and CSV seed report exporter shared by `chimera-cli` and `chimera-gui`.

use crate::ipc::{SeedInfoDto, StructureDto};
use serde::{Deserialize, Serialize};

/// Compact per-structure entry inside a unified [`SeedReport`].
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StructureReportEntry {
    pub kind: String,
    pub x: i64,
    pub y: i32,
    pub z: i64,
    pub nether_x: i64,
    pub nether_z: i64,
    pub tp_command: String,
    pub count: Option<u32>,
    pub details: Option<String>,
}

/// Compact, script-friendly seed report shared across CLI and GUI exports.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SeedReport {
    pub seed: String,
    pub version: String,
    pub tier_grade: String,
    pub score: f64,
    pub afk_center: Option<[i64; 3]>,
    pub nether_portal: Option<[i64; 3]>,
    pub tp_command: Option<String>,
    pub nether_tp_command: Option<String>,
    pub structures: Vec<StructureReportEntry>,
    pub summary: String,
}

fn is_nether_structure_kind(kind: &str) -> bool {
    let lower = kind.to_ascii_lowercase();
    lower.contains("nether")
        || lower.contains("fortress")
        || lower.contains("blaze")
        || lower.contains("bastion")
}

impl StructureReportEntry {
    #[must_use]
    pub fn from_dto(s: &StructureDto) -> Self {
        let y = s.y.unwrap_or(64);
        let (nether_x, nether_z, tp_command) = if is_nether_structure_kind(&s.kind) {
            (
                s.x,
                s.z,
                format!(
                    "/execute in minecraft:the_nether run tp @s {} {} {}",
                    s.x, y, s.z
                ),
            )
        } else {
            (
                s.x.div_euclid(8),
                s.z.div_euclid(8),
                format!("/tp @s {} {} {}", s.x, y, s.z),
            )
        };

        Self {
            kind: s.kind.clone(),
            x: s.x,
            y,
            z: s.z,
            nether_x,
            nether_z,
            tp_command,
            count: s.count,
            details: s.details.clone(),
        }
    }
}

impl SeedReport {
    /// Builds a compact [`SeedReport`] from a [`SeedInfoDto`] and Minecraft version string.
    #[must_use]
    pub fn from_dto(dto: &SeedInfoDto, version: &str) -> Self {
        let afk_center = dto.afk_sweet_spot.map(|(x, y, z)| [x, y, z]);
        let nether_portal = afk_center
            .map(|[x, _, z]| [x.div_euclid(8), 120, z.div_euclid(8)])
            .or_else(|| dto.nether_coords.map(|(nx, nz)| [nx, 120, nz]));

        let tp_command = afk_center.map(|[x, y, z]| format!("/tp @s {} {} {}", x, y, z));
        let nether_tp_command = nether_portal.map(|[nx, ny, nz]| {
            format!(
                "/execute in minecraft:the_nether run tp @s {} {} {}",
                nx, ny, nz
            )
        });

        let structures: Vec<StructureReportEntry> = dto
            .structures
            .iter()
            .map(StructureReportEntry::from_dto)
            .collect();

        let summary = if !structures.is_empty() {
            structures
                .iter()
                .map(|s| match s.count {
                    Some(c) if c > 1 => format!("{}({})@{} {}", s.kind, c, s.x, s.z),
                    _ => format!("{}@{} {}", s.kind, s.x, s.z),
                })
                .collect::<Vec<_>>()
                .join("; ")
        } else {
            dto.module_scores
                .iter()
                .map(|m| format!("{}:{:.1}", m.module_type, m.raw_value))
                .collect::<Vec<_>>()
                .join("; ")
        };

        Self {
            seed: dto.seed.to_string(),
            version: version.to_string(),
            tier_grade: dto.tier_grade.clone().unwrap_or_default(),
            score: (dto.score * 10.0).round() / 10.0,
            afk_center,
            nether_portal,
            tp_command,
            nether_tp_command,
            structures,
            summary,
        }
    }
}

/// Serializes a slice of [`SeedReport`] entries as pretty-printed JSON.
pub fn format_reports_json(reports: &[SeedReport]) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(reports)
}

/// Escapes a single CSV field according to RFC 4180.
#[must_use]
pub fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Formats a slice of [`SeedReport`] entries as a unified CSV table.
#[must_use]
pub fn format_reports_csv(reports: &[SeedReport]) -> String {
    let mut out = String::from(
        "seed,version,tier_grade,score,afk_x,afk_y,afk_z,nether_x,nether_y,nether_z,tp_command,nether_tp_command,summary\n",
    );
    for r in reports {
        let (ax, ay, az) = match r.afk_center {
            Some([x, y, z]) => (x.to_string(), y.to_string(), z.to_string()),
            None => (String::new(), String::new(), String::new()),
        };
        let (nx, ny, nz) = match r.nether_portal {
            Some([x, y, z]) => (x.to_string(), y.to_string(), z.to_string()),
            None => (String::new(), String::new(), String::new()),
        };
        let tp = r.tp_command.as_deref().unwrap_or("");
        let ntp = r.nether_tp_command.as_deref().unwrap_or("");
        let row = [
            csv_escape(&r.seed),
            csv_escape(&r.version),
            csv_escape(&r.tier_grade),
            format!("{:.1}", r.score),
            ax,
            ay,
            az,
            nx,
            ny,
            nz,
            csv_escape(tp),
            csv_escape(ntp),
            csv_escape(&r.summary),
        ]
        .join(",");
        out.push_str(&row);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::ModuleScoreDto;

    fn sample_dto() -> SeedInfoDto {
        SeedInfoDto {
            seed: 95701492956686685,
            structures: vec![
                StructureDto {
                    kind: "witch_hut_1".into(),
                    x: -10,
                    z: -1,
                    y: Some(64),
                    count: Some(4),
                    details: Some("Hut 1".into()),
                },
                StructureDto {
                    kind: "nether_fortress".into(),
                    x: 160,
                    z: -80,
                    y: Some(64),
                    count: Some(5),
                    details: Some("5 crossroads, \"SSV\"".into()),
                },
            ],
            module_scores: vec![ModuleScoreDto {
                module_type: "WitchHutCluster".into(),
                raw_value: 4.0,
                weighted_score: 1200.0,
                details: "quad hut".into(),
            }],
            slime_heatmap: None,
            score: 1234.56,
            tier_grade: Some("S+".into()),
            afk_sweet_spot: Some((-10, 128, -1)),
            nether_coords: Some((-1, 0)), // intentional trunc-div value to verify div_euclid wins
            synergy_multiplier: Some(1.2),
        }
    }

    #[test]
    fn test_seed_report_preserves_i64_and_uses_floor_div_nether() {
        let report = SeedReport::from_dto(&sample_dto(), "1.21");
        assert_eq!(report.seed, "95701492956686685");
        assert_eq!(report.version, "1.21");
        assert_eq!(report.tier_grade, "S+");
        assert_eq!(report.score, 1234.6);
        assert_eq!(report.afk_center, Some([-10, 128, -1]));
        // (-10).div_euclid(8) == -2, (-1).div_euclid(8) == -1
        assert_eq!(report.nether_portal, Some([-2, 120, -1]));
        assert_eq!(report.tp_command.as_deref(), Some("/tp @s -10 128 -1"));
        assert_eq!(
            report.nether_tp_command.as_deref(),
            Some("/execute in minecraft:the_nether run tp @s -2 120 -1")
        );
        assert_eq!(report.structures[0].tp_command, "/tp @s -10 64 -1");
        assert_eq!(
            report.structures[1].tp_command,
            "/execute in minecraft:the_nether run tp @s 160 64 -80"
        );
        assert_eq!(report.structures[1].nether_x, 160);
        assert_eq!(report.structures[1].nether_z, -80);
    }

    #[test]
    fn test_json_roundtrip_and_csv_escaping() {
        let mut dto = sample_dto();
        dto.structures[0].kind = "witch, \"hut\"".into();
        let report = SeedReport::from_dto(&dto, "1.21");

        let json = format_reports_json(&[report.clone()]).expect("json serialize");
        let parsed: Vec<SeedReport> = serde_json::from_str(&json).expect("json deserialize");
        assert_eq!(parsed, vec![report.clone()]);

        let csv = format_reports_csv(&[report]);
        let mut lines = csv.lines();
        assert_eq!(
            lines.next(),
            Some("seed,version,tier_grade,score,afk_x,afk_y,afk_z,nether_x,nether_y,nether_z,tp_command,nether_tp_command,summary")
        );
        let row = lines.next().expect("csv data row");
        assert!(row.starts_with("95701492956686685,1.21,S+,1234.6,-10,128,-1,-2,120,-1,"));
        assert!(row.contains("/tp @s -10 128 -1"));
        assert!(row.contains("/execute in minecraft:the_nether run tp @s -2 120 -1"));
        assert!(row.contains("\"witch, \"\"hut\"\"(4)@-10 -1; nether_fortress(5)@160 -80\""));
    }
}
