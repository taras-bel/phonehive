// tftp.rs — minimal RFC 1350 TFTP client (RRQ, octet mode).
//
// Fetching a phone config (`SEP<MAC>.cnf.xml`) from a TFTP server needs no
// privileges, unlike the DHCP/CDP sniffing paths of the original tool.

use std::io;
use std::net::UdpSocket;
use std::time::Duration;

pub const BLOCK: usize = 512;

fn put_u16(v: u16, out: &mut Vec<u8>) {
    out.extend_from_slice(&v.to_be_bytes());
}

/// Build a read request: opcode 1, filename, 0, "octet", 0.
pub fn rrq(filename: &str) -> Vec<u8> {
    let mut p = Vec::new();
    put_u16(1, &mut p);
    p.extend_from_slice(filename.as_bytes());
    p.push(0);
    p.extend_from_slice(b"octet");
    p.push(0);
    p
}

fn ack(block: u16) -> [u8; 4] {
    let mut a = [0u8; 4];
    a[0] = 0;
    a[1] = 4;
    a[2] = (block >> 8) as u8;
    a[3] = block as u8;
    a
}

/// Parse one packet: returns (opcode, block, payload).
fn parse(buf: &[u8]) -> Option<(u16, u16, Vec<u8>)> {
    if buf.len() < 4 {
        return None;
    }
    let op = u16::from_be_bytes([buf[0], buf[1]]);
    let block = u16::from_be_bytes([buf[2], buf[3]]);
    Some((op, block, buf[4..].to_vec()))
}

/// Download `filename` from `server:port`. Retries each block a few times.
pub fn get(server: &str, port: u16, filename: &str, timeout: Duration, retries: u32) -> io::Result<Vec<u8>> {
    let bind = if server.contains(':') { "[::]:0" } else { "0.0.0.0:0" };
    let sock = UdpSocket::bind(bind)?;
    sock.set_read_timeout(Some(timeout))?;
    sock.connect((server, port))?;
    sock.send(&rrq(filename))?;

    let mut out = Vec::new();
    let mut expect: u16 = 1;
    let mut buf = [0u8; 4 + BLOCK];
    loop {
        let mut attempt = 0;
        let (op, block, data) = loop {
            match sock.recv(&mut buf) {
                Ok(n) => match parse(&buf[..n]) {
                    Some(p) => break p,
                    None => return Err(io::Error::new(io::ErrorKind::InvalidData, "short TFTP packet")),
                },
                Err(e) => {
                    attempt += 1;
                    if attempt > retries {
                        return Err(e);
                    }
                    // Re-send the last ACK (or the request when nothing was ACKed yet).
                    if expect > 1 {
                        sock.send(&ack(expect - 1))?;
                    } else {
                        sock.send(&rrq(filename))?;
                    }
                }
            }
        };
        match op {
            3 => {
                if block == expect {
                    out.extend_from_slice(&data);
                    sock.send(&ack(block))?;
                    if data.len() < BLOCK {
                        return Ok(out);
                    }
                    expect = expect.wrapping_add(1);
                } else {
                    // Duplicate or stale block: acknowledge it again.
                    sock.send(&ack(block))?;
                }
            }
            5 => {
                let msg = String::from_utf8_lossy(&data).to_string();
                return Err(io::Error::new(io::ErrorKind::Other, format!("TFTP error: {}", msg)));
            }
            _ => {
                return Err(io::Error::new(io::ErrorKind::InvalidData, format!("unexpected TFTP opcode {}", op)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rrq_layout() {
        assert_eq!(rrq("SEP001122334455.cnf.xml"), b"\x00\x01SEP001122334455.cnf.xml\x00octet\x00".to_vec());
    }

    #[test]
    fn ack_layout_and_parse() {
        assert_eq!(ack(258), [0, 4, 1, 2]);
        let (op, block, data) = parse(&[0, 3, 0, 7, b'h', b'i']).unwrap();
        assert_eq!((op, block, data), (3, 7, b"hi".to_vec()));
    }
}
