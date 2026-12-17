//! Minimal SQLite wrapper linking system libsqlite3.
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};

#[repr(C)]
struct Sqlite3 {
    _private: [u8; 0],
}

#[repr(C)]
struct Sqlite3Stmt {
    _private: [u8; 0],
}

type Destructor = Option<unsafe extern "C" fn(*mut c_void)>;

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
const SQLITE_OPEN_CREATE: c_int = 0x0000_0004;

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open_v2(
        filename: *const c_char,
        db: *mut *mut Sqlite3,
        flags: c_int,
        vfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close_v2(db: *mut Sqlite3) -> c_int;
    fn sqlite3_errmsg(db: *mut Sqlite3) -> *const c_char;
    fn sqlite3_busy_timeout(db: *mut Sqlite3, ms: c_int) -> c_int;
    fn sqlite3_exec(
        db: *mut Sqlite3,
        sql: *const c_char,
        callback: Option<unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_prepare_v2(
        db: *mut Sqlite3,
        sql: *const c_char,
        n_byte: c_int,
        stmt: *mut *mut Sqlite3Stmt,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut Sqlite3Stmt,
        index: c_int,
        value: *const c_char,
        n: c_int,
        destructor: Destructor,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_column_text(stmt: *mut Sqlite3Stmt, col: c_int) -> *const u8;
    fn sqlite3_finalize(stmt: *mut Sqlite3Stmt) -> c_int;
}

unsafe fn transient() -> Destructor {
    std::mem::transmute::<isize, Destructor>(-1)
}

pub struct Db {
    raw: *mut Sqlite3,
}

impl Db {
    pub fn open(path: &str) -> Result<Self, String> {
        let path = CString::new(path).map_err(|_| "database path contains NUL".to_string())?;
        let mut raw: *mut Sqlite3 = std::ptr::null_mut();
        let flags = SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE;
        let rc = unsafe { sqlite3_open_v2(path.as_ptr(), &mut raw, flags, std::ptr::null()) };
        if rc != SQLITE_OK {
            let message = if raw.is_null() {
                "sqlite open failed".to_string()
            } else {
                unsafe { CStr::from_ptr(sqlite3_errmsg(raw)) }
                    .to_string_lossy()
                    .into_owned()
            };
            if !raw.is_null() {
                unsafe { sqlite3_close_v2(raw) };
            }
            return Err(message);
        }
        unsafe { sqlite3_busy_timeout(raw, 2_000) };
        Ok(Self { raw })
    }

    fn message(&self) -> String {
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.raw)) }
            .to_string_lossy()
            .into_owned()
    }

    pub fn exec(&self, sql: &str) -> Result<(), String> {
        let sql = CString::new(sql).map_err(|_| "SQL contains NUL".to_string())?;
        let mut errmsg: *mut c_char = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_exec(
                self.raw,
                sql.as_ptr(),
                None,
                std::ptr::null_mut(),
                &mut errmsg,
            )
        };
        if rc == SQLITE_OK {
            return Ok(());
        }
        let message = if errmsg.is_null() {
            self.message()
        } else {
            let text = unsafe { CStr::from_ptr(errmsg) }
                .to_string_lossy()
                .into_owned();
            unsafe { sqlite3_free(errmsg as *mut c_void) };
            text
        };
        Err(message)
    }

    fn prepared(&self, sql: &str, params: &[&str]) -> Result<*mut Sqlite3Stmt, String> {
        let sql = CString::new(sql).map_err(|_| "SQL contains NUL".to_string())?;
        let mut stmt: *mut Sqlite3Stmt = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_prepare_v2(self.raw, sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
        };
        if rc != SQLITE_OK {
            return Err(self.message());
        }
        for (index, value) in params.iter().enumerate() {
            let value = CString::new(*value).map_err(|_| "value contains NUL".to_string())?;
            let rc = unsafe {
                sqlite3_bind_text(
                    stmt,
                    (index + 1) as c_int,
                    value.as_ptr(),
                    -1,
                    transient(),
                )
            };
            if rc != SQLITE_OK {
                unsafe { sqlite3_finalize(stmt) };
                return Err(self.message());
            }
        }
        Ok(stmt)
    }

    pub fn execute(&self, sql: &str, params: &[&str]) -> Result<(), String> {
        let stmt = self.prepared(sql, params)?;
        let rc = unsafe { sqlite3_step(stmt) };
        let error = if rc != SQLITE_DONE { Some(self.message()) } else { None };
        unsafe { sqlite3_finalize(stmt) };
        error.map_or(Ok(()), Err)
    }

    pub fn query(&self, sql: &str, params: &[&str]) -> Result<Vec<Vec<String>>, String> {
        let stmt = self.prepared(sql, params)?;
        let mut rows = Vec::new();
        loop {
            let rc = unsafe { sqlite3_step(stmt) };
            if rc == SQLITE_ROW {
                let value = unsafe {
                    let pointer = sqlite3_column_text(stmt, 0);
                    if pointer.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(pointer as *const c_char)
                            .to_string_lossy()
                            .into_owned()
                    }
                };
                rows.push(vec![value]);
            } else if rc == SQLITE_DONE {
                break;
            } else {
                let error = self.message();
                unsafe { sqlite3_finalize(stmt) };
                return Err(error);
            }
        }
        unsafe { sqlite3_finalize(stmt) };
        Ok(rows)
    }
}

impl Drop for Db {
    fn drop(&mut self) {
        unsafe { sqlite3_close_v2(self.raw) };
    }
}

#[cfg(test)]
mod tests {
    use super::Db;

    fn temp_db(tag: &str) -> String {
        let path = std::env::temp_dir().join(format!(
            "kv-db-{tag}-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        path.display().to_string()
    }

    #[test]
    fn round_trip_and_overwrite() {
        let path = temp_db("roundtrip");
        let db = Db::open(&path).expect("open");
        db.exec("CREATE TABLE kv(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .expect("schema");
        db.execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            &["greeting", "hello"],
        )
        .expect("write");
        let rows = db
            .query("SELECT value FROM kv WHERE key = ?1", &["greeting"])
            .expect("read");
        assert_eq!(rows, vec![vec!["hello".to_string()]]);
        db.execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            &["greeting", "bye"],
        )
        .expect("overwrite");
        assert_eq!(
            db.query("SELECT value FROM kv WHERE key = ?1", &["greeting"])
                .expect("read"),
            vec![vec!["bye".to_string()]]
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn delete_then_read_is_empty() {
        let path = temp_db("delete");
        let db = Db::open(&path).expect("open");
        db.exec("CREATE TABLE kv(key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .expect("schema");
        db.execute(
            "INSERT INTO kv(key,value) VALUES(?1,?2)",
            &["k", "v"],
        )
        .expect("write");
        db.execute("DELETE FROM kv WHERE key = ?1", &["k"])
            .expect("delete");
        assert!(db
            .query("SELECT value FROM kv WHERE key = ?1", &["k"])
            .expect("read")
            .is_empty());
        let _ = std::fs::remove_file(&path);
    }
}
