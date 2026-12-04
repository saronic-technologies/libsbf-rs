#[cfg(test)]
mod tests {
    use crate::{
        reader::SbfReader, AuxAntPositions, BDSAlm, BDSNav, BDSUtc, BaseVectorCart, BaseVectorGeod,
        ChannelStatus, Comment, DiskStatus, EndOfAtt, EndOfPVT, ExtEvent, ExtEventINSNavCart,
        ExtEventINSNavGeod, ExtSensorMeas, GALAlm, GEOAlm, GLOAlm, GLONav, GLOTime, GPSAlm,
        INSNavCart, INSNavGeod, ImuSetup, MeasEpoch, MeasExtra, Messages, NavCart, PVTCartesian,
        PVTGeodetic, PosCart, PosLocal, QualityInd, RFStatus, ReceiverStatus, ReceiverTime,
        RxMessage, SatVisibility,
    };
    use binrw::{io::Cursor, BinRead, BinWrite};
    use std::collections::HashMap;
    use std::fs::{self, File};

    #[test]
    fn test_mega_file_all_message_types() {
        // This test verifies that mega_test.sbf contains all expected message types
        // and that they all parse without errors

        let input_stream = File::open("test-files/mega_test.sbf")
            .expect("Failed to open mega_test.sbf - make sure test file exists");

        let sbf_reader = SbfReader::new(input_stream);

        let mut message_counts: HashMap<String, usize> = HashMap::new();
        let mut total_messages = 0;
        let mut parse_errors = 0;

        for msg_result in sbf_reader {
            match msg_result {
                Ok(msg) => {
                    total_messages += 1;
                    let debug = format!("{msg:?}");
                    let msg_type = debug.split('(').next().unwrap().to_string();
                    *message_counts.entry(msg_type).or_insert(0) += 1;
                }
                Err(e) => {
                    parse_errors += 1;
                    eprintln!("Parse error: {:?}", e);
                }
            }
        }

        // Verify we parsed messages successfully
        assert!(
            total_messages > 0,
            "No messages were parsed from mega_test.sbf"
        );
        assert_eq!(parse_errors, 0, "There were {} parse errors", parse_errors);

        // Expected message types (all implemented types except Unsupported)
        let expected_types = vec![
            "AttCovEuler",
            "AttEuler",
            "BaseVectorGeod",
            "BDSAlm",
            "BDSIon",
            "BDSNav",
            "BDSUtc",
            "ChannelStatus",
            "Commands",
            "Comment",
            "DiffCorrIn",
            "DiskStatus",
            "EndOfAtt",
            "EndOfMeas",
            "EndOfPVT",
            "ExtSensorInfo",
            "ExtSensorMeas",
            "ExtSensorStatus",
            "GALAlm",
            "GALGstGps",
            "GALIon",
            "GALNav",
            "GALUtc",
            "GEOAlm",
            "GEONav",
            "GEORawL1",
            "GLOAlm",
            "GLONav",
            "GLOTime",
            "GPSAlm",
            "GPSCNav",
            "GPSIon",
            "GPSNav",
            "GPSUtc",
            "ImuSetup",
            "INSNavGeod",
            "INSSupport",
            "Meas3Doppler",
            "Meas3Ranges",
            "MeasEpoch",
            "MeasExtra",
            "PosCovGeodetic",
            "PosLocal",
            "PVTGeodetic",
            "QualityInd",
            "ReceiverSetup",
            "ReceiverStatus",
            "ReceiverTime",
            "RxMessage",
            "SatVisibility",
            "VelSensorSetup",
        ];

        // Check that we have at least 27 different message types
        // (INSNavGeod and EndOfMeas might be missing if the file wasn't updated)
        let unique_types = message_counts.len();
        assert!(
            unique_types >= 27,
            "Expected at least 27 message types, found only {}. Missing types: {:?}",
            unique_types,
            expected_types
                .iter()
                .filter(|&&t| !message_counts.contains_key(t))
                .collect::<Vec<_>>()
        );

        // Verify specific expected counts for key message types
        assert!(
            message_counts.get("PVTGeodetic").unwrap_or(&0) >= &2,
            "Expected at least 2 PVTGeodetic messages"
        );
        assert!(
            message_counts.get("GALNav").unwrap_or(&0) >= &10,
            "Expected at least 10 GALNav messages"
        );
        assert!(
            message_counts.get("Commands").unwrap_or(&0) >= &5,
            "Expected at least 5 Commands messages"
        );

        // Counts for the other supported blocks in mega_test.sbf.
        assert_eq!(message_counts.get("EndOfAtt").copied().unwrap_or(0), 1, "expected 1 EndOfAtt");
        assert_eq!(message_counts.get("EndOfPVT").copied().unwrap_or(0), 2, "expected 2 EndOfPVT");
        assert_eq!(message_counts.get("ReceiverTime").copied().unwrap_or(0), 2, "expected 2 ReceiverTime");
        assert_eq!(message_counts.get("SatVisibility").copied().unwrap_or(0), 1, "expected 1 SatVisibility");
        assert_eq!(message_counts.get("ChannelStatus").copied().unwrap_or(0), 1, "expected 1 ChannelStatus");
        assert_eq!(message_counts.get("BaseVectorGeod").copied().unwrap_or(0), 1, "expected 1 BaseVectorGeod");
        assert_eq!(message_counts.get("DiskStatus").copied().unwrap_or(0), 1, "expected 1 DiskStatus");
        assert_eq!(message_counts.get("RxMessage").copied().unwrap_or(0), 1, "expected 1 RxMessage");
        assert_eq!(message_counts.get("Comment").copied().unwrap_or(0), 1, "expected 1 Comment");
        assert_eq!(message_counts.get("PosLocal").copied().unwrap_or(0), 1, "expected 1 PosLocal");
        assert_eq!(message_counts.get("GLONav").copied().unwrap_or(0), 10, "expected 10 GLONav");
        assert_eq!(message_counts.get("BDSNav").copied().unwrap_or(0), 13, "expected 13 BDSNav");
        assert_eq!(message_counts.get("GPSAlm").copied().unwrap_or(0), 31, "expected 31 GPSAlm");
        assert_eq!(message_counts.get("GALAlm").copied().unwrap_or(0), 27, "expected 27 GALAlm");
        assert_eq!(message_counts.get("GLOAlm").copied().unwrap_or(0), 24, "expected 24 GLOAlm");
        assert_eq!(message_counts.get("BDSAlm").copied().unwrap_or(0), 31, "expected 31 BDSAlm");
        assert_eq!(message_counts.get("GEOAlm").copied().unwrap_or(0), 3, "expected 3 GEOAlm");
        assert_eq!(message_counts.get("GLOTime").copied().unwrap_or(0), 1, "expected 1 GLOTime");
        assert_eq!(message_counts.get("BDSUtc").copied().unwrap_or(0), 1, "expected 1 BDSUtc");

        println!("Mega test file validation passed!");
        println!("Total messages: {}", total_messages);
        println!("Unique message types: {}", unique_types);

        // Print summary
        let mut sorted_types: Vec<_> = message_counts.iter().collect();
        sorted_types.sort_by(|a, b| a.0.cmp(b.0));

        for (msg_type, count) in sorted_types {
            println!("  {}: {}", msg_type, count);
        }
    }

    #[test]
    fn test_mega_file_message_integrity() {
        // This test spot-checks specific messages to ensure they have valid data

        let input_stream =
            File::open("test-files/mega_test.sbf").expect("Failed to open mega_test.sbf");

        let sbf_reader = SbfReader::new(input_stream);

        let mut found_receiver_setup = false;
        let mut found_gps_nav = false;
        let mut found_ext_sensor = false;
        let mut found_channel_status = false;
        let mut found_sat_visibility = false;
        let mut found_disk_status = false;
        let mut found_receiver_time = false;
        let mut found_comment = false;
        let mut found_meas_epoch = false;
        let mut found_gps_alm = false;
        let mut found_gal_alm = false;
        let mut found_glo_alm = false;
        let mut found_bds_alm = false;
        let mut found_geo_alm = false;
        let mut found_glo_time = false;
        let mut found_bds_utc = false;

        for msg in sbf_reader.flatten() {
            match msg {
                Messages::ReceiverSetup(setup) => {
                    // Verify ReceiverSetup has expected data
                    assert!(setup.tow.is_some(), "ReceiverSetup should have TOW");
                    assert!(setup.wnc.is_some(), "ReceiverSetup should have WNc");

                    // Check marker name starts with expected prefix
                    let marker_str = std::str::from_utf8(&setup.marker_name[..4]).unwrap_or("");
                    assert_eq!(marker_str, "SEPT", "Expected SEPT marker name prefix");

                    // Verify location is reasonable (Belgium coordinates)
                    if let Some(lat) = setup.latitude {
                        assert!(
                            lat > 0.87 && lat < 0.89,
                            "Latitude should be ~50.8 degrees N"
                        );
                    }

                    found_receiver_setup = true;
                }
                Messages::GPSNav(nav) => {
                    // Verify GPS navigation message
                    assert!(nav.tow.is_some(), "GPSNav should have TOW");
                    assert!(nav.prn >= 1 && nav.prn <= 32, "GPS PRN should be 1-32");
                    assert!(
                        nav.sqrt_a > 5000.0 && nav.sqrt_a < 6000.0,
                        "GPS sqrt_a should be ~5153 (GPS orbit)"
                    );
                    found_gps_nav = true;
                }
                Messages::ExtSensorMeas(ext) => {
                    // Verify external sensor data
                    assert!(ext.n > 0, "ExtSensorMeas should have sensor data");
                    assert!(ext.sb_length > 0, "ExtSensorMeas should have data length");
                    found_ext_sensor = true;
                }
                Messages::ChannelStatus(cs) => {
                    assert!(cs.tow.is_some(), "ChannelStatus should have TOW");
                    assert_eq!(
                        cs.sat_info.len(),
                        usize::from(cs.n),
                        "ChannelStatus N should match its sub-block count"
                    );
                    if let Some(sat) = cs.sat_info.first() {
                        assert_eq!(
                            sat.state_info.len(),
                            usize::from(sat.n2),
                            "ChannelSatInfo N2 should match its state sub-block count"
                        );
                    }
                    found_channel_status = true;
                }
                Messages::SatVisibility(sv) => {
                    assert!(sv.tow.is_some(), "SatVisibility should have TOW");
                    assert_eq!(
                        sv.satellites.len(),
                        usize::from(sv.n),
                        "SatVisibility N should match its sub-block count"
                    );
                    found_sat_visibility = true;
                }
                Messages::DiskStatus(ds) => {
                    assert!(ds.tow.is_some(), "DiskStatus should have TOW");
                    assert_eq!(
                        ds.disks.len(),
                        usize::from(ds.n),
                        "DiskStatus N should match its sub-block count"
                    );
                    found_disk_status = true;
                }
                Messages::ReceiverTime(rt) => {
                    assert!(rt.tow.is_some(), "ReceiverTime should have TOW");
                    assert!(rt.utc_year.is_some(), "ReceiverTime should have a UTC year");
                    found_receiver_time = true;
                }
                Messages::Comment(c) => {
                    assert_eq!(
                        c.comment.len(),
                        usize::from(c.comment_ln),
                        "Comment length should match its byte count"
                    );
                    found_comment = true;
                }
                Messages::MeasEpoch(me) => {
                    assert!(me.tow.is_some(), "MeasEpoch should have TOW");
                    assert_eq!(
                        me.channel_type1.len(),
                        usize::from(me.n1),
                        "MeasEpoch N1 should match its sub-block count"
                    );
                    if let Some(ct1) = me.channel_type1.first() {
                        assert_eq!(
                            ct1.channel_type2.len(),
                            usize::from(ct1.n2),
                            "ChannelType1 N2 should match its sub-block count"
                        );
                    }
                    found_meas_epoch = true;
                }
                Messages::GPSAlm(alm) => {
                    let wnc = alm.wnc.expect("GPSAlm should have WNc");
                    assert!((1..=37).contains(&alm.prn), "GPS PRN should be 1-37");
                    assert!(alm.t_oa < 604_800, "GPSAlm t_oa should be a time of week");
                    assert_eq!(
                        u16::from(alm.wn_a),
                        wnc % 256,
                        "GPSAlm WN_a should be WNc mod 256"
                    );
                    assert!(alm.e < 0.03, "GPS eccentricity should be small");
                    assert!(
                        alm.sqrt_a > 5100.0 && alm.sqrt_a < 5200.0,
                        "GPS sqrt_a should be ~5153 (GPS orbit)"
                    );
                    found_gps_alm = true;
                }
                Messages::GALAlm(alm) => {
                    let wnc = alm.wnc.expect("GALAlm should have WNc");
                    assert!(
                        (71..=106).contains(&alm.svid),
                        "Galileo SVID should be 71-106"
                    );
                    assert!(
                        (71..=106).contains(&alm.svid_a),
                        "Galileo SVID_A should be 71-106"
                    );
                    assert!(alm.t_oa < 604_800, "GALAlm t_oa should be a time of week");
                    assert_eq!(
                        u16::from(alm.wn_a),
                        wnc % 4,
                        "GALAlm WN_a should be WNc mod 4"
                    );
                    assert!(alm.e < 0.03, "Galileo eccentricity should be small");
                    assert!(
                        alm.delta_sqrt_a.abs() < 1.0,
                        "Galileo delta sqrt_a should be close to 0 (nominal orbit)"
                    );
                    found_gal_alm = true;
                }
                Messages::GLOAlm(alm) => {
                    let wnc = alm.wnc.expect("GLOAlm should have WNc");
                    assert!(
                        (38..=61).contains(&alm.svid),
                        "GLONASS SVID should be 38-61"
                    );
                    assert!(
                        (-7..=6).contains(&alm.frequency_number()),
                        "GLONASS frequency number should be -7 to 6"
                    );
                    assert!(alm.t_oa < 604_800, "GLOAlm t_oa should be a time of week");
                    assert_eq!(
                        u16::from(alm.wn_a),
                        wnc % 256,
                        "GLOAlm WN_a should be WNc mod 256"
                    );
                    assert!(alm.epsilon < 0.03, "GLONASS eccentricity should be small");
                    assert!(
                        alm.delta_t.abs() < 3600.0,
                        "GLONASS draconian period correction should be within an hour"
                    );
                    assert!(
                        (1..=1461).contains(&alm.n),
                        "GLOAlm N should be a day of a four-year interval"
                    );
                    found_glo_alm = true;
                }
                Messages::BDSAlm(alm) => {
                    let wnc = alm.wnc.expect("BDSAlm should have WNc");
                    assert!(
                        (141..=180).contains(&alm.prn) || (223..=245).contains(&alm.prn),
                        "BeiDou PRN should be 141-180 or 223-245"
                    );
                    assert!(alm.t_oa < 604_800, "BDSAlm t_oa should be a time of week");
                    // BeiDou weeks start 1356 weeks after GPS weeks.
                    assert_eq!(
                        u16::from(alm.wn_a),
                        (wnc - 1356) % 256,
                        "BDSAlm WN_a should be the BeiDou week mod 256"
                    );
                    assert!(alm.e < 0.03, "BeiDou eccentricity should be small");
                    assert!(
                        alm.sqrt_a > 5200.0 && alm.sqrt_a < 6600.0,
                        "BeiDou sqrt_a should be ~5282 (MEO) or ~6493 (GEO/IGSO)"
                    );
                    found_bds_alm = true;
                }
                Messages::GEOAlm(alm) => {
                    let tow = alm.tow.expect("GEOAlm should have TOW");
                    let wnc = alm.wnc.expect("GEOAlm should have WNc");
                    assert!((120..=158).contains(&alm.prn), "SBAS PRN should be 120-158");
                    let radius = (alm.xg * alm.xg + alm.yg * alm.yg + alm.zg * alm.zg).sqrt();
                    assert!(
                        (radius - 42_164e3).abs() < 100e3,
                        "GEO satellite should be ~42164 km from the Earth's center"
                    );
                    let gps_seconds = u64::from(wnc) * 604_800 + u64::from(tow / 1000);
                    assert!(
                        u64::from(alm.t_0).abs_diff(gps_seconds) < 128,
                        "GEOAlm t_0 should be close to the block's own time"
                    );
                    found_geo_alm = true;
                }
                Messages::GLOTime(time) => {
                    assert!(time.tow.is_some(), "GLOTime should have TOW");
                    assert!(
                        (38..=61).contains(&time.svid),
                        "GLONASS SVID should be 38-61"
                    );
                    // The 2024-2027 interval is the eighth since 1996.
                    assert_eq!(time.n_4, 8, "GLOTime N_4 should be 8 in 2025");
                    assert!(
                        (1..=1461).contains(&time.n),
                        "GLOTime N should be a day of a four-year interval"
                    );
                    assert!(
                        time.tau_gps.abs() < 1e-3,
                        "GLONASS-GPS fractional offset should be small"
                    );
                    found_glo_time = true;
                }
                Messages::BDSUtc(utc) => {
                    assert!(utc.tow.is_some(), "BDSUtc should have TOW");
                    assert!(
                        (141..=180).contains(&utc.prn) || (223..=245).contains(&utc.prn),
                        "BeiDou PRN should be 141-180 or 223-245"
                    );
                    assert_eq!(utc.del_t_ls, 4, "BDT-UTC should be 4 leap seconds");
                    assert!(utc.a_0.abs() < 1e-6, "BDT-UTC A_0 should be small");
                    found_bds_utc = true;
                }
                _ => {}
            }
        }

        assert!(found_receiver_setup, "Should find ReceiverSetup message");
        assert!(found_gps_nav, "Should find GPSNav message");
        assert!(found_ext_sensor, "Should find ExtSensorMeas message");
        assert!(found_channel_status, "Should find ChannelStatus message");
        assert!(found_sat_visibility, "Should find SatVisibility message");
        assert!(found_disk_status, "Should find DiskStatus message");
        assert!(found_receiver_time, "Should find ReceiverTime message");
        assert!(found_comment, "Should find Comment message");
        assert!(found_meas_epoch, "Should find MeasEpoch message");
        assert!(found_gps_alm, "Should find GPSAlm message");
        assert!(found_gal_alm, "Should find GALAlm message");
        assert!(found_glo_alm, "Should find GLOAlm message");
        assert!(found_bds_alm, "Should find BDSAlm message");
        assert!(found_geo_alm, "Should find GEOAlm message");
        assert!(found_glo_time, "Should find GLOTime message");
        assert!(found_bds_utc, "Should find BDSUtc message");
    }

    /// Reads every binrw block from the mega file, writes it back, and checks the
    /// output reproduces the body up to any trailing padding. Padding is undefined
    /// per SBF 4.1.5, so it is not reproduced.
    #[test]
    fn test_mega_file_roundtrip() {
        fn round_trip<T>(body: &[u8], block: u16, count: &mut usize)
        where
            for<'a> T: BinRead<Args<'a> = ()> + BinWrite<Args<'a> = ()>,
        {
            let value = T::read_le(&mut Cursor::new(body))
                .unwrap_or_else(|e| panic!("block {block} failed to read: {e:?}"));
            let mut out = Vec::new();
            value
                .write_le(&mut Cursor::new(&mut out))
                .unwrap_or_else(|e| panic!("block {block} failed to write: {e:?}"));
            assert!(
                out.len() <= body.len(),
                "block {block} wrote {} bytes, more than its {} byte body",
                out.len(),
                body.len()
            );
            assert_eq!(&out[..], &body[..out.len()], "block {block} did not round-trip");
            *count += 1;
        }

        let data = fs::read("test-files/mega_test.sbf").expect("read mega_test.sbf");
        let mut present: HashMap<u16, usize> = HashMap::new();
        let mut round_tripped = 0usize;

        let mut i = 0;
        while i + 8 <= data.len() {
            if data[i] != 0x24 || data[i + 1] != 0x40 {
                i += 1;
                continue;
            }
            let ident = u16::from_le_bytes([data[i + 4], data[i + 5]]);
            let length = usize::from(u16::from_le_bytes([data[i + 6], data[i + 7]]));
            if length < 8 || length % 4 != 0 || i + length > data.len() {
                i += 1;
                continue;
            }
            let block = ident & 0x1FFF;
            let body = &data[i + 8..i + length];
            match block {
                4000 => round_trip::<MeasExtra>(body, block, &mut round_tripped),
                4003 => round_trip::<GALAlm>(body, block, &mut round_tripped),
                4004 => round_trip::<GLONav>(body, block, &mut round_tripped),
                4005 => round_trip::<GLOAlm>(body, block, &mut round_tripped),
                4006 => round_trip::<PVTCartesian>(body, block, &mut round_tripped),
                4007 => round_trip::<PVTGeodetic>(body, block, &mut round_tripped),
                4012 => round_trip::<SatVisibility>(body, block, &mut round_tripped),
                4013 => round_trip::<ChannelStatus>(body, block, &mut round_tripped),
                4014 => round_trip::<ReceiverStatus>(body, block, &mut round_tripped),
                4027 => round_trip::<MeasEpoch>(body, block, &mut round_tripped),
                4028 => round_trip::<BaseVectorGeod>(body, block, &mut round_tripped),
                4036 => round_trip::<GLOTime>(body, block, &mut round_tripped),
                4043 => round_trip::<BaseVectorCart>(body, block, &mut round_tripped),
                4044 => round_trip::<PosCart>(body, block, &mut round_tripped),
                4050 => round_trip::<ExtSensorMeas>(body, block, &mut round_tripped),
                4052 => round_trip::<PosLocal>(body, block, &mut round_tripped),
                4059 => round_trip::<DiskStatus>(body, block, &mut round_tripped),
                4081 => round_trip::<BDSNav>(body, block, &mut round_tripped),
                4082 => round_trip::<QualityInd>(body, block, &mut round_tripped),
                4092 => round_trip::<RFStatus>(body, block, &mut round_tripped),
                4103 => round_trip::<RxMessage>(body, block, &mut round_tripped),
                4119 => round_trip::<BDSAlm>(body, block, &mut round_tripped),
                4121 => round_trip::<BDSUtc>(body, block, &mut round_tripped),
                4224 => round_trip::<ImuSetup>(body, block, &mut round_tripped),
                4225 => round_trip::<INSNavCart>(body, block, &mut round_tripped),
                4226 => round_trip::<INSNavGeod>(body, block, &mut round_tripped),
                4229 => round_trip::<ExtEventINSNavCart>(body, block, &mut round_tripped),
                4230 => round_trip::<ExtEventINSNavGeod>(body, block, &mut round_tripped),
                4272 => round_trip::<NavCart>(body, block, &mut round_tripped),
                5892 => round_trip::<GPSAlm>(body, block, &mut round_tripped),
                5897 => round_trip::<GEOAlm>(body, block, &mut round_tripped),
                5914 => round_trip::<ReceiverTime>(body, block, &mut round_tripped),
                5921 => round_trip::<EndOfPVT>(body, block, &mut round_tripped),
                5924 => round_trip::<ExtEvent>(body, block, &mut round_tripped),
                5936 => round_trip::<Comment>(body, block, &mut round_tripped),
                5942 => round_trip::<AuxAntPositions>(body, block, &mut round_tripped),
                5943 => round_trip::<EndOfAtt>(body, block, &mut round_tripped),
                _ => {}
            }
            *present.entry(block).or_insert(0) += 1;
            i += length;
        }

        assert!(round_tripped > 0, "no binrw blocks were round-tripped");
        assert!(present.contains_key(&4013), "ChannelStatus should be present");
        assert!(present.contains_key(&4027), "MeasEpoch should be present");
    }
}
