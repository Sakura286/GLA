use std::{path::Path, time::Duration};

use rusqlite::{Connection, backup::Backup};

use crate::StorageError;

pub fn backup_database(source: &Connection, destination: &Path) -> Result<(), StorageError> {
    let mut target = Connection::open(destination)?;
    let backup = Backup::new(source, &mut target)?;
    backup.run_to_completion(16, Duration::from_millis(1), None)?;
    drop(backup);
    target
        .close()
        .map_err(|(_, error)| StorageError::from(error))?;
    Ok(())
}
