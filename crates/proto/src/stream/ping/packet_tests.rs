use crate::stream::ping::packet::{SunshinePing, SunshinePingPacket};

#[test]
fn sunshine_ping_packet() {
    let assert_packet_eq = |expected_packet: SunshinePingPacket, expected_data: [u8; 20]| {
        // Test serialize
        let mut buffer = [0u8; 20];
        expected_packet.serialize(&mut buffer);
        assert_eq!(buffer, expected_data);

        // Test deserialize
        let decoded = SunshinePingPacket::deserialize(&expected_data);
        assert_eq!(decoded.payload.0, expected_packet.payload.0);
        assert_eq!(decoded.sequence_number, expected_packet.sequence_number);
    };

    let packet = SunshinePingPacket {
        payload: SunshinePing([
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD,
            0xEE, 0xFF,
        ]),
        sequence_number: 0xAABBCCDD,
    };

    let expected_bytes = [
        // payload (16 bytes)
        0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE,
        0xFF, // sequence_number (big endian)
        0xAA, 0xBB, 0xCC, 0xDD,
    ];

    assert_packet_eq(packet, expected_bytes);
}
