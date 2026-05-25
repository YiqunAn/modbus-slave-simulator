use crate::schema::ProjectFile;
use anyhow::{Context, Result};
use std::io::{Read, Seek, Write};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

pub fn write_project<W: Write + Seek>(writer: W, project: &ProjectFile) -> Result<()> {
    let mut zip = ZipWriter::new(writer);
    let options = SimpleFileOptions::default();
    let json = serde_json::to_vec_pretty(project).context("serialize project.json")?;
    zip.start_file("project.json", options)
        .context("start project.json")?;
    zip.write_all(&json).context("write project.json")?;
    zip.add_directory("rules/", options)
        .context("add rules directory")?;
    zip.add_directory("scripts/", options)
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
    let project = serde_json::from_str(&json).context("parse project.json")?;
    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::{read_project, write_project};
    use crate::schema::ProjectFile;
    use simulation_engine::model::SlaveConfig;
    use std::io::Cursor;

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
}
