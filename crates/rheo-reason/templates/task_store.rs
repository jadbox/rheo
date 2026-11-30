use std::fs;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: u32,
    pub title: String,
    pub done: bool,
}

#[derive(Debug)]
pub struct Store {
    pub next_id: u32,
    pub tasks: Vec<Task>,
}

impl Default for Store {
    fn default() -> Self {
        Self {
            next_id: 1,
            tasks: Vec::new(),
        }
    }
}

impl Store {
    pub fn load(path: &Path) -> Self {
        let Ok(text) = fs::read_to_string(path) else {
            return Self::default();
        };
        let mut store = Self::default();
        for line in text.lines() {
            let mut parts = line.splitn(3, '|');
            let (Some(id), Some(done), Some(title)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let Ok(id) = id.parse::<u32>() else {
                continue;
            };
            store.tasks.push(Task {
                id,
                title: title.to_string(),
                done: done == "1",
            });
            if id >= store.next_id {
                store.next_id = id + 1;
            }
        }
        store
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let mut out = String::new();
        for task in &self.tasks {
            out.push_str(&format!(
                "{}|{}|{}\n",
                task.id,
                u8::from(task.done),
                task.title
            ));
        }
        fs::write(path, out)
    }

    pub fn add(&mut self, title: &str) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.tasks.push(Task {
            id,
            title: title.to_string(),
            done: false,
        });
        id
    }

    pub fn complete(&mut self, id: u32) -> bool {
        let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) else {
            return false;
        };
        task.done = true;
        true
    }

    pub fn pending(&self) -> usize {
        self.tasks.iter().filter(|task| !task.done).count()
    }
}
