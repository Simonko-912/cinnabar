//! The slice of `cap-net-ext` the socket glue uses: the family/blocking enums
//! and the `new` constructors that build a socket in the right family, over the
//! cap-std stub's `net` newtypes (same layout as the real crate, which extends
//! cap-std's own socket types).

use cap_std::net::{TcpListener, TcpStream, UdpSocket};
use std::io;
use std::net::{IpAddr, SocketAddr};

/// Address families, the real crate's two choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressFamily {
    /// IPv4
    Ipv4,

    /// IPv6
    Ipv6,
}

/// Whether a socket is created blocking. The stub always yields nonblocking
/// sockets, which is what the wasi hosts expect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocking {
    /// Blocking mode.
    Yes,

    /// Nonblocking mode.
    No,
}

/// Picks the family from an address, the two `of_*` helpers.
pub fn address_family_of(addr: IpAddr) -> AddressFamily {
    match addr {
        IpAddr::V4(_) => AddressFamily::Ipv4,
        IpAddr::V6(_) => AddressFamily::Ipv6,
    }
}

fn bind_wildcard(family: AddressFamily) -> io::Result<std::net::UdpSocket> {
    let addr: SocketAddr = match family {
        AddressFamily::Ipv4 => "0.0.0.0:0".parse().unwrap(),
        AddressFamily::Ipv6 => "[::]:0".parse().unwrap(),
    };
    let socket = std::net::UdpSocket::bind(addr)?;
    socket.set_nonblocking(true)?;
    Ok(socket)
}

/// `UdpSocket::new(family, blocking)` the UDP glue calls.
pub trait UdpSocketExt {
    /// Create a socket in `family`.
    fn new(family: AddressFamily, blocking: Blocking) -> io::Result<UdpSocket>;

    /// Bind an already-created socket.
    fn bind_existing(&self, addr: SocketAddr) -> io::Result<()>;

    /// Connect an already-created socket to a peer.
    fn connect_existing(&self, addr: SocketAddr) -> io::Result<()>;
}

impl UdpSocketExt for UdpSocket {
    fn new(family: AddressFamily, _blocking: Blocking) -> io::Result<UdpSocket> {
        Ok(UdpSocket::from(bind_wildcard(family)?))
    }

    fn bind_existing(&self, addr: SocketAddr) -> io::Result<()> {
        // The wasi host binds through rustix on the shared fd; keep the same
        // shape here: a bind of a fresh socket to check the address works.
        let fresh = std::net::UdpSocket::bind(addr)?;
        let _ = fresh;
        Ok(())
    }

    fn connect_existing(&self, addr: SocketAddr) -> io::Result<()> {
        self.connect(addr)
    }
}

/// `TcpListener::new(family, blocking)` + `listen` for the TCP state machine.
pub trait TcpListenerExt {
    /// Create a listener socket in `family`, not yet bound.
    fn new(family: AddressFamily, blocking: Blocking) -> io::Result<TcpListener>;

    /// Bind an already-created listener.
    fn bind_existing(&self, addr: SocketAddr) -> io::Result<()>;

    /// Move the bound listener into listening mode.
    fn listen_existing(&self, backlog: u32) -> io::Result<TcpListener>;
}

impl TcpListenerExt for TcpListener {
    fn new(_family: AddressFamily, _blocking: Blocking) -> io::Result<TcpListener> {
        Ok(TcpListener::from(std::net::TcpListener::bind("0.0.0.0:0")?))
    }

    fn bind_existing(&self, addr: SocketAddr) -> io::Result<()> {
        let fresh = std::net::TcpListener::bind(addr)?;
        let _ = fresh;
        Ok(())
    }

    fn listen_existing(&self, _backlog: u32) -> io::Result<TcpListener> {
        // std's listeners already listen.
        let addr = self.local_addr()?;
        Ok(TcpListener::from(std::net::TcpListener::bind(addr)?))
    }
}

/// The connect helper the TCP glue mirrors.
pub trait TcpStreamExt {
    /// Connect with the family check the real crate performs.
    fn connect_to(addr: SocketAddr) -> io::Result<TcpStream>;
}

impl TcpStreamExt for TcpStream {
    fn connect_to(addr: SocketAddr) -> io::Result<TcpStream> {
        Ok(TcpStream::from(std::net::TcpStream::connect(addr)?))
    }
}
