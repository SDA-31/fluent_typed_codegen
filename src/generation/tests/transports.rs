//! Minimal test transports. Neither the archive nor the server knows about inheritance.
use std::{
	fs,
	io::{Read, Write},
	net::{TcpListener, TcpStream},
	path::Path,
	time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(5);

pub fn http(module: &str) -> Vec<u8> {
	let server = TcpListener::bind(("127.0.0.1", 0)).unwrap();
	let address = server.local_addr().unwrap();
	let mut client = TcpStream::connect_timeout(&address, TIMEOUT).unwrap();
	client.set_write_timeout(Some(TIMEOUT)).unwrap();
	client.set_read_timeout(Some(TIMEOUT)).unwrap();
	let request = format!("GET /{module} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
	client.write_all(request.as_bytes()).unwrap();

	let (mut connection, peer) = server.accept().unwrap();
	assert_eq!(peer, client.local_addr().unwrap());
	connection.set_read_timeout(Some(TIMEOUT)).unwrap();
	connection.set_write_timeout(Some(TIMEOUT)).unwrap();
	let mut header = vec![0; request.len()];
	connection.read_exact(&mut header).unwrap();
	let request = std::str::from_utf8(&header).unwrap();
	let path = request.split_ascii_whitespace().nth(1).unwrap();
	assert_eq!(path, "/ru-KZ/menu.ftl");
	let bytes = fs::read(Path::new("delivery").join(&path[1..])).unwrap();
	write!(
		connection,
		"HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
		bytes.len()
	)
	.unwrap();
	connection.write_all(&bytes).unwrap();
	drop(connection);

	let mut response = Vec::new();
	client.read_to_end(&mut response).unwrap();
	let end = response.windows(4).position(|s| s == b"\r\n\r\n").unwrap();
	let header = std::str::from_utf8(&response[..end]).unwrap();
	assert!(header.starts_with("HTTP/1.1 200 OK\r\n"));
	let length = header
		.lines()
		.find_map(|line| line.strip_prefix("Content-Length: "))
		.unwrap()
		.parse::<usize>()
		.unwrap();
	let body = response.split_off(end + 4);
	assert_eq!(body.len(), length);
	body
}

pub fn archive(module: &str) -> Vec<u8> {
	// Each record has a NUL-terminated name, a little-endian byte count and raw FTL.
	let mut bundle = Vec::new();

	for path in ["ru/menu.ftl", "ru-KZ/menu.ftl", "en/menu.ftl"] {
		let payload = fs::read(Path::new("delivery").join(path)).unwrap();
		bundle.extend_from_slice(path.as_bytes());
		bundle.push(0);
		bundle.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
		bundle.extend_from_slice(&payload);
	}

	fs::write("delivery.pack", bundle).unwrap();
	let file = fs::read("delivery.pack").unwrap();
	let mut rest = file.as_slice();

	while !rest.is_empty() {
		let end = rest.iter().position(|&byte| byte == 0).unwrap();
		let (name, data) = rest.split_at(end);
		let size = u32::from_le_bytes(data[1..5].try_into().unwrap());
		let (payload, next) = data[5..].split_at(size as usize);

		if name == module.as_bytes() {
			return payload.to_vec();
		}

		rest = next;
	}

	panic!("archive does not contain {module}")
}
