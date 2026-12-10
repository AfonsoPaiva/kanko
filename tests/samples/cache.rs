use std::collections::HashMap;
use std::sync::Mutex;

pub struct MemoryCache {
    entries: Mutex<HashMap<String, String>>,
    limit: usize,
}

impl MemoryCache {
    pub fn new(limit: usize) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            limit,
        }
    }

    pub fn insert(&self, key: String, value: String) {
        let mut map = self.entries.lock().unwrap();
        if map.len() >= self.limit {
            map.clear();
        }
        map.insert(key, value);
    }

    pub fn get(&self, key: &str) -> Option<String> {
        let map = self.entries.lock().unwrap();
        map.get(key).cloned()
    }

    pub fn len(&self) -> usize {
        self.entries.lock().unwrap().len()
    }
}
