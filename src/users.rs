// users.rs
//
// Turns a numeric user ID (UID) into a user name, the way ps and top show
// it (Person A, architecture §11.2). Needed for the user column (FR-01),
// the user filter (FR-03) and per-user totals (FR-14).
//
// /etc/passwd is parsed by hand: one line per user,
// "name:password:uid:gid:comment:home:shell".
// Users that come from a network directory (LDAP) are not in /etc/passwd;
// they are shown as their number, which is also what ps does when it
// can't find a name.

use std::collections::HashMap;
use std::fs;

// The UID → name table, built once and reused every tick.
#[derive(Clone, Debug)]
pub struct UserTable {
    pub names: HashMap<u32, String>,
}

// Builds the table from the text of /etc/passwd.
// Lines that are empty, comments or broken are skipped.
// If a UID appears twice, the first name wins, like getpwuid(3).
pub fn parse_passwd(text: String) -> UserTable {
    let mut names = HashMap::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts: Vec<String> = Vec::new();
        for part in line.split(':') {
            parts.push(part.to_string());
        }
        // We need at least name, password and uid.
        if parts.len() < 3 {
            continue;
        }
        if let Ok(uid) = parts[2].parse::<u32>() {
            if !names.contains_key(&uid) {
                names.insert(uid, parts[0].clone());
            }
        }
    }
    UserTable { names }
}

// Reads /etc/passwd and builds the table. If the file can't be read the
// table is empty and every user is shown as a number (NFR-03).
pub fn load_user_table() -> UserTable {
    match fs::read(String::from("/etc/passwd")) {
        Ok(bytes) => parse_passwd(String::from_utf8_lossy(&bytes).to_string()),
        Err(_) => UserTable {
            names: HashMap::new(),
        },
    }
}

// Returns the name for a UID, the number as text if the UID has no name,
// or "-" if the UID itself is unknown (u32::MAX, see K-046).
pub fn user_name_for_uid(table: &UserTable, uid: u32) -> String {
    if uid == u32::MAX {
        return String::from("-");
    }
    match table.names.get(&uid) {
        Some(name) => name.clone(),
        None => uid.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\n\
                          # a comment\n\
                          \n\
                          daemon:x:1:1:daemon:/usr/sbin:/usr/sbin/nologin\n\
                          alice:x:1000:1000:Alice,,,:/home/alice:/bin/bash\n\
                          broken-line\n\
                          toor:x:0:0:second root:/root:/bin/sh\n";

    #[test]
    fn names_are_found() {
        let table = parse_passwd(PASSWD.to_string());
        assert_eq!(user_name_for_uid(&table, 0), "root");
        assert_eq!(user_name_for_uid(&table, 1000), "alice");
    }

    #[test]
    fn unknown_uid_shows_the_number() {
        let table = parse_passwd(PASSWD.to_string());
        assert_eq!(user_name_for_uid(&table, 4242), "4242");
        assert_eq!(user_name_for_uid(&table, u32::MAX), "-");
    }

    #[test]
    fn first_name_wins_and_bad_lines_are_skipped() {
        let table = parse_passwd(PASSWD.to_string());
        // "toor" also has UID 0, but root comes first.
        assert_eq!(user_name_for_uid(&table, 0), "root");
        assert_eq!(table.names.len(), 3);
    }
}
