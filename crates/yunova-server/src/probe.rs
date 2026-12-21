use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    time::Duration,
};

// 仅供容器内部探针使用；不访问任意 URL，不跟随重定向。
pub fn check(bind: SocketAddr) -> bool {
    let ip = match bind.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
        IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(Ipv6Addr::LOCALHOST),
        ip => ip,
    };
    let address = SocketAddr::new(ip, bind.port());
    let timeout = Duration::from_secs(2);
    let Ok(mut stream) = TcpStream::connect_timeout(&address, timeout) else {
        return false;
    };
    if stream.set_read_timeout(Some(timeout)).is_err()
        || stream.set_write_timeout(Some(timeout)).is_err()
        || stream.write_all(b"GET /api/v1/health/ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n").is_err()
    {
        return false;
    }
    let mut reader = BufReader::with_capacity(128, stream);
    let mut line = Vec::new();
    // 读取有上限，故障端不能让探针无界分配。
    if reader
        .by_ref()
        .take(128)
        .read_until(b'\n', &mut line)
        .is_err()
    {
        return false;
    }
    line == b"HTTP/1.1 200 OK\r\n" || line == b"HTTP/1.0 200 OK\r\n"
}
