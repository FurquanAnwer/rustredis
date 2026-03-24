use std::collections::HashMap;
use std::env;
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, RwLock};
use std::thread;

type Db = Arc<RwLock<HashMap<String, String>>>;

fn main() -> io::Result<()> {
    let addr = env::var("RUSTREDIS_ADDR").unwrap_or_else(|_| "127.0.0.1:6379".to_string());
    let listener = TcpListener::bind(&addr)?;
    let db = Arc::new(RwLock::new(HashMap::new()));

    println!("rustredis listening on {addr}");

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let db = Arc::clone(&db);
                thread::spawn(move || {
                    if let Err(err) = handle_client(stream, db) {
                        eprintln!("client error: {err}");
                    }
                });
            }
            Err(err) => eprintln!("accept error: {err}"),
        }
    }

    Ok(())
}

fn handle_client(stream: TcpStream, db: Db) -> io::Result<()> {
    let reader_stream = stream.try_clone()?;
    let mut reader = BufReader::new(reader_stream);
    let mut writer = stream;

    loop {
        let command = match parse_resp_array(&mut reader) {
            Ok(parts) => parts,
            Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(err) => {
                writer.write_all(error("ERR protocol error").as_bytes())?;
                writer.flush()?;
                return Err(err);
            }
        };

        if command.is_empty() {
            writer.write_all(error("ERR empty command").as_bytes())?;
            writer.flush()?;
            continue;
        }

        let response = execute(command, &db);
        writer.write_all(response.as_bytes())?;
        writer.flush()?;
    }

}

fn parse_resp_array<R: BufRead>(reader: &mut R) -> io::Result<Vec<String>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "connection closed",
        ));
    }

    if !line.starts_with('*') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "expected array prefix",
        ));
    }

    let item_count = parse_count(&line[1..])?;
    let mut parts = Vec::with_capacity(item_count);

    for _ in 0..item_count {
        line.clear();
        reader.read_line(&mut line)?;
        if !line.starts_with('$') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "expected bulk string prefix",
            ));
        }

        let byte_count = parse_count(&line[1..])?;
        let mut bytes = vec![0_u8; byte_count + 2];
        reader.read_exact(&mut bytes)?;

        if &bytes[byte_count..] != b"\r\n" {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "bulk string missing CRLF",
            ));
        }

        let value = String::from_utf8(bytes[..byte_count].to_vec())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid utf-8"))?;
        parts.push(value);
    }

    Ok(parts)
}

fn parse_count(raw: &str) -> io::Result<usize> {
    raw.trim_end()
        .parse::<usize>()
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid integer"))
}

fn execute(command: Vec<String>, db: &Db) -> String {
    let opcode = command[0].to_ascii_uppercase();

    match opcode.as_str() {
        "PING" => {
            if command.len() > 2 {
                return error("ERR wrong number of arguments for 'ping' command");
            }

            if let Some(message) = command.get(1) {
                bulk_string(message)
            } else {
                simple_string("PONG")
            }
        }
        "ECHO" => {
            if command.len() != 2 {
                return error("ERR wrong number of arguments for 'echo' command");
            }

            bulk_string(&command[1])
        }
        "SET" => {
            if command.len() != 3 {
                return error("ERR wrong number of arguments for 'set' command");
            }

            let mut store = match db.write() {
                Ok(store) => store,
                Err(_) => return error("ERR internal lock failure"),
            };
            store.insert(command[1].clone(), command[2].clone());
            simple_string("OK")
        }
        "GET" => {
            if command.len() != 2 {
                return error("ERR wrong number of arguments for 'get' command");
            }

            let store = match db.read() {
                Ok(store) => store,
                Err(_) => return error("ERR internal lock failure"),
            };

            match store.get(&command[1]) {
                Some(value) => bulk_string(value),
                None => null_bulk_string(),
            }
        }
        _ => error("ERR unknown command"),
    }
}

fn simple_string(value: &str) -> String {
    format!("+{value}\r\n")
}

fn bulk_string(value: &str) -> String {
    format!("${}\r\n{value}\r\n", value.len())
}

fn null_bulk_string() -> String {
    "$-1\r\n".to_string()
}

fn error(message: &str) -> String {
    format!("-{message}\r\n")
}
