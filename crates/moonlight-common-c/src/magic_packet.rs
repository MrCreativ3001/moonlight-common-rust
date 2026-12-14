use std::{
    io,
    net::{Ipv4Addr, SocketAddrV4, UdpSocket},
};

use moonlight_common_types::mac::MacAddress;

pub fn broadcast_magic_packet(mac: MacAddress) -> Result<(), io::Error> {
    let mut magic_packet = [0u8; 6 * 17];

    magic_packet[0..6].copy_from_slice(&[255, 255, 255, 255, 255, 255]);
    for i in 1..17 {
        magic_packet[(i * 6)..((i + 1) * 6)].copy_from_slice(&mac.to_bytes());
    }

    let broadcast = SocketAddrV4::new(Ipv4Addr::new(255, 255, 255, 255), 9);

    let socket = UdpSocket::bind("0.0.0.0:0")?;

    socket.set_broadcast(true)?;
    socket.send_to(&magic_packet, broadcast)?;

    Ok(())
}
