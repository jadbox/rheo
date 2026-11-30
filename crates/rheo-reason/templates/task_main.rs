use std::io::Read;
use std::path::PathBuf;
use {binary}::store::Store;

fn main() {
    let mut file = PathBuf::from("tasks.db");
    let mut rest: Vec<String> = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--file" {
            if let Some(path) = args.next() {
                file = PathBuf::from(path);
            }
        } else {
            rest.push(arg);
        }
    }
    let command = rest.first().map(String::as_str).unwrap_or("list");
    let tail = rest.get(1..).unwrap_or(&[]);
    let mut store = Store::load(&file);
    match command {
        "add" => {
            let title = tail.first().cloned().unwrap_or_else(|| {
                let mut text = String::new();
                let _ = std::io::stdin().read_to_string(&mut text);
                text.trim().to_string()
            });
            if title.is_empty() {
                eprintln!("a title is required");
                std::process::exit(2);
            }
            let id = store.add(&title);
            if let Err(error) = store.save(&file) {
                eprintln!("{error}");
                std::process::exit(1);
            }
            println!("added {id}: {title}");
        }
        "list" => {
            if store.tasks.is_empty() {
                println!("(no tasks)");
            }
            for task in &store.tasks {
                println!("{} {} {}", if task.done { "x" } else { " " }, task.id, task.title);
            }
        }
        "done" => {
            let Some(id) = tail.first().and_then(|text| text.parse::<u32>().ok()) else {
                eprintln!("done needs a task id");
                std::process::exit(2);
            };
            if !store.complete(id) {
                eprintln!("no task {id}");
                std::process::exit(1);
            }
            let _ = store.save(&file);
            println!("completed {id}");
        }
        "pending" => println!("{}", store.pending()),
        other => {
            eprintln!("unknown command: {other}");
            std::process::exit(2);
        }
    }
}
