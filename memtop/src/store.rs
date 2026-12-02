use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::fs::File;
use std::io::ErrorKind;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub trait KvTable {
    fn set(&mut self, key: &str, fields: &[(String, String)]) -> Result<(), String>;
    fn del(&mut self, key: &str) -> Result<(), String>;
    fn keys(&self) -> Result<Vec<String>, String>;
}

#[derive(Default, Debug)]
pub struct MemTable {
    data: BTreeMap<String, Vec<(String, String)>>,
}

impl MemTable {
    pub fn get(&self, key: &str) -> Option<&Vec<(String, String)>> {
        self.data.get(key)
    }
}

impl KvTable for MemTable {
    fn set(&mut self, key: &str, fields: &[(String, String)]) -> Result<(), String> {
        let key_data = self.data.entry(String::from(key)).or_default();

        for (new_name, new_value) in fields {
            let mut found = false;
            for (old_name, old_value) in key_data.iter_mut() {
                if new_name == old_name {
                    *old_value = new_value.clone();
                    found = true;
                    break;
                }
            }
            if !found {
                key_data.push((new_name.clone(), new_value.clone()));
            }
        }

        Ok(())
    }
    fn del(&mut self, key: &str) -> Result<(), String> {
        match self.data.remove(key) {
            Some(_) => Ok(()),
            None => Err(format!("{} does not exists", key)),
        }
    }
    fn keys(&self) -> Result<Vec<String>, String> {
        Ok(self.data.keys().cloned().collect())
    }
}

#[derive(Default, Debug)]
pub struct JsonDataFile {
    pub path: String,
    pub data: Value,
}

impl JsonDataFile {
    pub fn new(path: impl Into<String>) -> Result<Self, Box<dyn Error>> {
        let path = path.into();

        let data = match fs::read_to_string(&path) {
            Ok(contents) => serde_json::from_str(&contents)?,
            Err(e) if e.kind() == ErrorKind::NotFound => json!({}),
            Err(e) => return Err(e.into()),
        };

        Ok(Self { path, data })
    }

    pub fn save(&self) -> Result<(), Box<dyn Error>> {
        let target_path = Path::new(&self.path);

        if let Some(parent) = target_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }

        let mut tmp_os_str = target_path.as_os_str().to_os_string();
        tmp_os_str.push(format!(".{}.tmp", std::process::id()));
        let tmp_path = PathBuf::from(tmp_os_str);

        let write_result = (|| -> Result<(), Box<dyn Error>> {
            let contents = serde_json::to_string_pretty(&self.data)?;
            let mut file = File::create(&tmp_path)?;
            file.write_all(contents.as_bytes())?;
            file.sync_all()?; // Ensures data hits disk, not just OS cache
            Ok(())
        })();

        if let Err(e) = write_result {
            let _ = fs::remove_file(&tmp_path);
            return Err(e);
        }

        if let Err(e) = fs::rename(&tmp_path, target_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(e.into());
        }

        Ok(())
    }
}

impl Drop for JsonDataFile {
    fn drop(&mut self) {
        self.save().expect("Failed to save the json file");
    }
}

pub struct JsonFileTable {
    name: String,
    store: Rc<RefCell<JsonDataFile>>,
}

impl JsonFileTable {
    pub fn new(name: impl Into<String>, store: Rc<RefCell<JsonDataFile>>) -> Self {
        Self {
            name: name.into(),
            store,
        }
    }
    pub fn get(&self, key: &str) -> Option<Vec<(String, String)>> {
        let mut result = Vec::<(String, String)>::new();
        let file = self.store.borrow();
        let stored_data = &file.data.get(&self.name)?.get(key)?;
        let map = stored_data.as_object()?;

        for (k, v) in map {
            if let Some(val_str) = v.as_str() {
                result.push((k.clone(), val_str.to_string()));
            }
        }

        Some(result)
    }
}

impl KvTable for JsonFileTable {
    fn set(&mut self, key: &str, fields: &[(String, String)]) -> Result<(), String> {
        if !fields.is_empty() {
            let mut file = self.store.borrow_mut();

            let table = file
                .data
                .as_object_mut()
                .ok_or_else(|| "Root JSON is not an object".to_string())?
                .entry(&self.name)
                .or_insert_with(|| json!({}));

            let stored_data = table
                .as_object_mut()
                .ok_or_else(|| format!("Table '{}' is not an object", self.name))?
                .entry(key)
                .or_insert_with(|| json!({}));

            for (new_name, new_value) in fields {
                stored_data[new_name] = json!(new_value);
            }

            file.save().map_err(|e| e.to_string())?;
        }
        Ok(())
    }
    fn del(&mut self, key: &str) -> Result<(), String> {
        let mut file = self.store.borrow_mut();

        if let Some(table_data) = file.data.get_mut(&self.name) {
            let table_data_map = table_data.as_object_mut().expect("Invalid table format");

            match table_data_map.remove(key) {
                Some(_) => {
                    if table_data_map.is_empty() {
                        file.data
                            .as_object_mut()
                            .expect("Table is not an object")
                            .remove(&self.name);
                    }
                    file.save().map_err(|e| e.to_string())?;
                    Ok(())
                }
                None => Err(format!("{} does not exists", key)),
            }
        } else {
            Ok(())
        }
    }

    fn keys(&self) -> Result<Vec<String>, String> {
        let file = self.store.borrow();

        let Some(map) = file.data.get(&self.name).and_then(|v| v.as_object()) else {
            return Ok(Vec::<String>::new());
        };

        Ok(map.keys().cloned().collect())
    }
}
