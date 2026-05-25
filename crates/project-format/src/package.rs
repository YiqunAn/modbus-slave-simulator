use crate::schema::{CURRENT_SCHEMA_VERSION, ProjectFile};
use anyhow::{Context, Result, bail};
use std::io::{Read, Seek, Write};
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

const FILE_PERMISSIONS: u32 = 0o644;
const DIRECTORY_PERMISSIONS: u32 = 0o755;

fn package_options(unix_permissions: u32) -> SimpleFileOptions {
    SimpleFileOptions::default()
        .last_modified_time(DateTime::default())
        .compression_method(CompressionMethod::Stored)
        .unix_permissions(unix_permissions)
}

fn validate_schema_version(schema_version: u32) -> Result<()> {
    if schema_version != CURRENT_SCHEMA_VERSION {
        bail!(
            "unsupported schema_version {}; expected {}",
            schema_version,
            CURRENT_SCHEMA_VERSION
        );
    }

    Ok(())
}

pub fn write_project<W: Write + Seek>(writer: W, project: &ProjectFile) -> Result<()> {
    validate_schema_version(project.schema_version)?;

    let mut zip = ZipWriter::new(writer);
    let file_options = package_options(FILE_PERMISSIONS);
    let directory_options = package_options(DIRECTORY_PERMISSIONS);
    let json = serde_json::to_vec_pretty(project).context("serialize project.json")?;
    zip.start_file("project.json", file_options)
        .context("start project.json")?;
    zip.write_all(&json).context("write project.json")?;
    zip.add_directory("rules/", directory_options)
        .context("add rules directory")?;
    zip.add_directory("scripts/", directory_options)
        .context("add scripts directory")?;
    zip.finish().context("finish .mbsim package")?;
    Ok(())
}

pub fn read_project<R: Read + Seek>(reader: R) -> Result<ProjectFile> {
    let mut zip = ZipArchive::new(reader).context("open .mbsim zip")?;
    let mut project_json = zip
        .by_name("project.json")
        .context("project.json missing")?;
    let mut json = String::new();
    project_json
        .read_to_string(&mut json)
        .context("read project.json")?;
    let project: ProjectFile = serde_json::from_str(&json).context("parse project.json")?;
    validate_schema_version(project.schema_version)?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::{read_project, write_project};
    use crate::schema::{CURRENT_SCHEMA_VERSION, ProjectFile};
    use simulation_engine::model::SlaveConfig;
    use std::{
        fs::File,
        io::{Cursor, Write},
        path::Path,
    };
    use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

    #[test]
    fn roundtrips_mbsim_package() {
        let mut project = ProjectFile::new("Factory bench");
        project.slaves.push(SlaveConfig::tcp("Slave A", 1, 1502));

        let mut bytes = Cursor::new(Vec::new());
        write_project(&mut bytes, &project).unwrap();
        bytes.set_position(0);
        let loaded = read_project(bytes).unwrap();

        assert_eq!(loaded.name, "Factory bench");
        assert_eq!(loaded.schema_version, 1);
        assert_eq!(loaded.slaves.len(), 1);
        assert_eq!(loaded.slaves[0].name, "Slave A");
    }

    #[test]
    fn rejects_unsupported_schema_version_on_read() {
        let mut bytes = Cursor::new(Vec::new());
        let mut zip = ZipWriter::new(&mut bytes);
        zip.start_file("project.json", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(
            br#"{
  "schema_version": 2,
  "name": "Future project",
  "slaves": []
}"#,
        )
        .unwrap();
        zip.finish().unwrap();

        bytes.set_position(0);
        let err = read_project(bytes).unwrap_err();

        assert!(
            err.to_string().contains("unsupported schema_version 2"),
            "{err:#}"
        );
    }

    #[test]
    fn rejects_unsupported_schema_version_on_write() {
        let mut project = ProjectFile::new("Future project");
        project.schema_version = CURRENT_SCHEMA_VERSION + 1;

        let err = write_project(Cursor::new(Vec::new()), &project).unwrap_err();

        assert!(
            err.to_string().contains("unsupported schema_version 2"),
            "{err:#}"
        );
    }

    #[test]
    fn writes_stable_zip_entry_metadata() {
        let project = ProjectFile::new("Stable project");
        let mut bytes = Cursor::new(Vec::new());

        write_project(&mut bytes, &project).unwrap();
        bytes.set_position(0);
        let mut archive = ZipArchive::new(bytes).unwrap();

        assert_eq!(archive.len(), 3);
        let expected = [
            ("project.json", false, 0o644),
            ("rules/", true, 0o755),
            ("scripts/", true, 0o755),
        ];

        for (index, (name, is_dir, mode)) in expected.iter().enumerate() {
            let entry = archive.by_index(index).unwrap();
            assert_eq!(entry.name(), *name);
            assert_eq!(entry.is_dir(), *is_dir);
            assert_eq!(entry.last_modified(), Some(DateTime::default()));
            assert_eq!(entry.compression(), CompressionMethod::Stored);
            assert_eq!(entry.unix_mode().map(|mode| mode & 0o777), Some(*mode));
        }
    }

    #[test]
    fn reads_basic_project_fixture() {
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/basic-project.mbsim");
        let file = File::open(fixture).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();

        let names = (0..archive.len())
            .map(|index| archive.by_index(index).unwrap().name().to_owned())
            .collect::<Vec<_>>();
        assert_eq!(names, ["project.json", "rules/", "scripts/"]);

        let file = archive.into_inner();
        let project = read_project(file).unwrap();

        assert_eq!(project.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(project.name, "Basic project");
        assert_eq!(project.slaves.len(), 1);
        assert_eq!(project.slaves[0].name, "Slave A");
        assert_eq!(project.slaves[0].unit_id, 1);
    }
}
