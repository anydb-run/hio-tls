# hio_tls

hio ಯ TLS ಪದರ. ಇದು [rustls](https://docs.rs/rustls) ನ ಬಫರ್‌ರಹಿತ ಸ್ಟೇಟ್‌ಮಷಿನ್ ಅನ್ನು ನೇರವಾಗಿ ಚಾಲಿಸುತ್ತದೆ ಮತ್ತು ಯಾವುದೇ `AsyncReadRentVec + AsyncWriteRentVec` ಸ್ಟ್ರೀಮ್ ಮೇಲೆ ಕಾರ್ಯನಿರ್ವಹಿಸುತ್ತದೆ; ಪ್ರತಿ ಕನೆಕ್ಷನ್‌ಗೆ 16 KB ರಿಸೀವ್/ಸೆಂಡ್ ಬಫರ್‌ಗಳು ಸದಾ ನಿರಂತರವಾಗಿ ಇರುವುದಿಲ್ಲ.

ಸಿಸ್ಟ್‌ಟೆಕ್ಸ್ಟ್‌ನನ್ನು ಒಂದು ಬಾಫರ್‌ ಪೂಲ್‌ ಬ್ಲಾಗ್‌ನಲ್ಲಿ ಓದಿದ ನಂತರ, ಅದನ್ನು ಮೂಲ ಸ್ಥಾನದಲ್ಲಿ rustls ಗೆ ನೀಡಲಾಗುತ್ತದೆ; ಅಭಿಸಂವಾದನೆಯಾದ ಪ್ಲೆಂಟೆಕ್ಸ್ಟ್‌ನ್ನು ಕರೆಯುವವರ ಬಾಫರ್‌ಗೆ ನೇರವಾಗಿ ಬರೆಯಲಾಗುತ್ತದೆ; ಬ್ಲಾಕ್‌ ಉಪಯೋಗ ಮುಗಿದ ತಕ್ಷಣ ಅದು ಪೂಲ್‌ಗೆ ಮರಳುತ್ತದೆ. ಖಾಲಿ ಸಮಯದಲ್ಲಿ ಕೆಪ್-ಅಲೈವ್ ಸಂಪರ್ಕಗಳು ಯಾವುದೇ ಬಾಫರ್‌ ಬ್ಲಾಕ್‌ಗಳನ್ನು ಅಲವಾಯಿಸುವುದಿಲ್ಲ; ಯೂಜರ್-ಸ್ಪೇಸ್ ಸ್ಥಿತಿ ಯಂತ್ರವು ಸುಮಾರು 1.2 KB.

ಡೀಫಾಲ್ಟ್‌ನಲ್ಲಿ ಈ ವೈಶಿಷ್ಟ್ಯ ಸಕ್ರಿಯವಾಗಿರುವುದಿಲ್ಲ. Linux ನಲ್ಲಿ `ktls` ಅನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಿದ ನಂತರ, ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಪೂರ್ಣಗೊಂಡ ತಕ್ಷಣ ರಿಸೀವ್/ಸೆಂಡ್ ಕೀಗಳನ್ನು ಕರ್ನೆಲ್‌ಗೆ ವಹಿಸಲಾಗುತ್ತದೆ: ರೆಕಾರ್ಡ್ ಸಂರಕ್ಷಣೆಯನ್ನು ಸಾಕೆಟ್‌ಗೆ ಸ್ಥಳಾಂತರಿಸಲಾಗುತ್ತದೆ, ಯೂಸರ್-ಸ್ಪೇಸ್ TLS ಮೆಮೊರಿ 0 ಗೆ ಇಳಿಯುತ್ತದೆ, `send_file` ಮುಂತಾದ ಝೀರೋ-ಕಾಪಿ ಸೆಂಡರ್‌ಗಳು ನೇರವಾಗಿ ಎನ್‌ಕ್ರಿಪ್ಟ್‌ಡ್ ಕನೆಕ್ಷನ್‌ನ ಮೇಲೆ ಕಾರ್ಯನಿರ್ವಹಿಸಬಹುದು. `ktls_compiled()` ಕರ್ನೆಲ್ ಅನ್ನು ಪತ್ತೆಹಚ್ಚದೆ, ಪ್ರಸ್ತುತ ಬಿಲ್ಡ್‌ನಲ್ಲಿ ಈ ಸಾಮರ್ಥ್ಯವಿದೆಯೇ ಎಂಬುದನ್ನು ಕಂಪೈಲ್ ಸಮಯದಲ್ಲಿ ವರದಿ ಮಾಡುತ್ತದೆ.

## ಕಾರ್ಯಕ್ಷಮತಾ ಮೌಲ್ಯಮಾಪನ

${ ./bench.md }

## ಮುಖ್ಯ ವಿಶೇಷತೆಗಳು

- ಬಾಫರ್‌ರಹಿತ ಸ್ಥಿತಿ ಯಂತ್ರ: ಸಂಪರ್ಕವು rustls ನ ಸ್ಥಿತಿಯನ್ನು ಮತ್ತು ಕೀ ಪ್ರಕರಣವನ್ನು ಮಾತ್ರ ಒಯ್ಯುತ್ತದೆ, ಬೆಳೆಯಬಹುದಾದ ರೆಕಾರ್ಡ್ ಡೌಬಲ್ ಬಾಫರ್‌ ಇಲ್ಲ.
- ಖಾಲಿ ಸಮಯದಲ್ಲಿ ಶೂನ್ಯ ಲವಾಯಿಕೆ: ಸಿಸ್ಟ್‌ಟೆಕ್ಸ್ಟ್ ವಿಂಡೋ (`rx_buf`) ಮತ್ತು ತಾತ್ಕಾಲಿಕ ಪ್ಲೆಂಟೆಕ್ಸ್ಟ್ (`PlainBuf`) ಎರಡು ಸ್ವಾವಲಂಬಿ ಆವಶ್ಯಕತೆ-ಪ್ರಕಾರ-ಅರ್ಥಹೀನ ಬ್ಲಾಕ್‌ಗಳು; ಪ್ರತಿಯೊಂದು ಕರಗಿರುವಾಗ ಅಥವಾ ಖಾಲಿ ಇರುವಾಗ ತಕ್ಷಣ `BufPool` ಗೆ ಮರಳುತ್ತದೆ, `live_block_cnt` 0 ಗೆ ಹಿಂತಿರುಗುತ್ತದೆ; ಸಿಸ್ಟ್‌ಟೆಕ್ಸ್ಟ್ ವಿಂಡೋ 4 KB ನಿಂದ ಆವಶ್ಯಕತೆ ಪ್ರಕಾರ ಬೆಳೆಯುತ್ತದೆ.
- ರೆಕಾರ್ಡ್-ಮಟ್ಟದ ಸ್ಟ್ರೀಮ್ ಓದು-ಬರಹ: ಒಮ್ಮೆ ಓದಿದಾಗ ಒಂದು ರೆಕಾರ್ಡ್ ಅನ್ನು ಸಂಸ್ಕರಿಸಲಾಗುತ್ತದೆ; ದೊಡ್ಡ ಬಫರ್‌ನಿಂದ ಬರೆಯುವಾಗ ಅದು ಸ್ವಯಂಚಾಲಿತವಾಗಿ ಹಲವು ರೆಕಾರ್ಡ್‌ಗಳಾಗಿ ವಿಭಜಿಸಲ್ಪಟ್ಟು, ಒಂದೇ ಕರೆಯೊಳಗೆ ಗರಿಷ್ಠ 64 KB ವರೆಗೆ ಸಮೂಹವಾಗಿ ಕಳುಹಿಸಲ್ಪಡುತ್ತದೆ. ಸಮೂಹಗೊಳಿಸಿದ ಸಿಫರ್‌ಟೆಕ್ಸ್ಟ್ ಅನ್ನು ಒಂದೇ ಪೂಲ್ ಬ್ಲಾಕ್ ಆಗಿ ಒಮ್ಮೆ `write_all` ಮೂಲಕ ಬರೆಯಲಾಗುತ್ತದೆ; ಸಣ್ಣ ಬಫರ್‌ನಲ್ಲಿ ಉಳಿದ ಪ್ಲೇನ್‌ಟೆಕ್ಸ್ಟ್ ಅನ್ನು ಮುಂದಿನ ಓದಿನವರೆಗೆ ತಾತ್ಕಾಲಿಕವಾಗಿ ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ. ತಾತ್ಕಾಲಿಕ ಸಂಗ್ರಹ ವಿಂಡೋವೂ ತುಂಬಿದಾಗ, rustls‌ನಲ್ಲಿ ಈಗಾಗಲೇ ಡಿಕ್ರಿಪ್ಟ್ ಆಗಿರುವ ರೆಕಾರ್ಡ್‌ಗಳನ್ನೂ ಮುಂದಿನ ಓದಿನವರೆಗೆ ಅಲ್ಲೇ ಉಳಿಸಲಾಗುತ್ತದೆ; ಅವು ಸಂಚಾರಕ್ಕಾಗಿ ಕಾಯುವುದಿಲ್ಲ.
- ಸ್ವಚ್ಛ ಏಕಾಂಶ-ಮುಚ್ಚುವಿಕೆ: ಯೂಜರ್-ಸ್ಪೇಸ್ ಮಾರ್ಗದ `shutdown` ಮೊದಲು `close_notify` ಕಳುಹಿಸಿ ನಂತರ ಆಧಾರದ ಬರಹ ದಿಕ್ಕನ್ನು ಮುಚ್ಚುತ್ತದೆ; ಪಾರ್ಟ್‌ನರ್ ಮುಚ್ಚಿದ ನಂತರ ಓದು 0 ಗೆ ವಾಪಸು ಮಾಡುತ್ತದೆ, ಕಡಿತವಾದರೆ `UnexpectedEof` ವರದಿ ಮಾಡುತ್ತದೆ.
- ಕರ್ನೆಲ್ ಅನ್‌ಲೋಡ್: `ktls` ವೈಶಿಷ್ಟ್ಯದ ಅಡಿಯಲ್ಲಿ, ಟ್ರಾನ್ಸ್‌ಮಿಷನ್‌ನ `AsKtlsFd` ಮೂಲಕ `ktls_supported()` ಮತ್ತು ನಗ್ಗ್ ಡಿಸ್ಕ್ರಿಪ್ಟರ್ ವರದಿ ಮಾಡಲಾಗುತ್ತದೆ; ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಪೂರ್ಣಗೊಂಡು ಉಳಿಕೆ ಡೇಟಾ ಇಲ್ಲದಿದ್ದಾಗ, ಕೀಗಳನ್ನು ಡ್ರೈವರ್‌ನ `install_ktls` ಗೆ ವಹಿಸಿ kTLS ಸ್ಥಾಪಿಸಲಾಗುತ್ತದೆ. ಟ್ರಾನ್ಸ್‌ಮಿಷನ್ ಅಥವಾ ಕರ್ನೆಲ್ ಬೆಂಬಲಿಸದಿದ್ದರೆ, ಯೂಸರ್-ಸ್ಪೇಸ್‌ನಲ್ಲೇ ನಿರ್ಬಾಧಕವಾಗಿ ಉಳಿಯುತ್ತದೆ. ಈ crate ನೇರವಾಗಿ `hio_linux_sys` ಅನ್ನು ಅವಲಂಬಿಸುವುದಿಲ್ಲ.
- ಟ್ರಾನ್ಸ್‌ಪರೆಂಟ್ ಪಾಸ್‌ಥ್ರೂ ಮತ್ತು ಶೂನ್ಯ ಕಪ್ಲಿಂಗ್: `TlsStream` ಅನ್ನು `AsDriverSock` ಗೆ ಫಾರ್ವರ್ಡ್ ಮಾಡಲಾಗುತ್ತದೆ, ಹೀಗಾಗಿ `hio_fs::send_file` ಅನ್ನು ನೇರವಾಗಿ TLS ಸ್ಟ್ರೀಮ್‌ಗೆ ಬರೆಯಬಹುದು; ಈ crate ಖಾಲಿ ಸಮಯದ ಬ್ಯಾಚ್ ಲಿಸನಿಂಗ್ ವೈಶಿಷ್ಟ್ಯದೊಂದಿಗೆ ನೇರವಾಗಿ ಕಪ್ಲ್ ಆಗಿರುವುದಿಲ್ಲ, ಕರೆಗಾರರು ಖಾಲಿ ಸಮಯದಲ್ಲಿ `into_parts` / `from_parts` ಮೂಲಕ ಅಡಿಪಾಯದ `TcpStream` ಮತ್ತು `TlsState` ಅನ್ನು ಪಡೆದು, ಅವುಗಳನ್ನು `hio_tcp::idle::IdleTcpSet` ಗೆ ವಹಿಸಬಹುದು.
- ALPN ನೆಗೋಷಿಯೇಷನ್: `alpn_protocol` ಹ್ಯಾಂಡ್‌ಶೇಕ್‌ನಲ್ಲಿ ಆಯ್ಕೆಯಾದ ಅಪ್ಲಿಕೇಶನ್ ಪ್ರೋಟೋಕಾಲ್ ಅನ್ನು ಹಿಂತಿರುಗಿಸುತ್ತದೆ; 16 ಬೈಟ್‌ಗಳ ಸಂಕುಚಿತ ಇನ್‌ಲೈನ್ ಸಂಗ್ರಹಣೆಯಲ್ಲಿ ಸಾಮಾನ್ಯ ಪ್ರೋಟೋಕಾಲ್‌ಗಳು ಮತ್ತು 14 ಅಕ್ಷರಗಳನ್ನು ಮೀರದ ಕಸ್ಟಮ್ ಪ್ರೋಟೋಕಾಲ್‌ಗಳನ್ನು ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ, ಅದಕ್ಕಿಂತ ಉದ್ದವಾದ ಪ್ರೋಟೋಕಾಲ್‌ಗಳು ಸ್ವಯಂಚಾಲಿತವಾಗಿ ಸ್ಲಿಮ್-ಬಾಕ್ಸ್ ಸಂಗ್ರಹಣೆಗೆ ಹಿಂದಿರುಗುತ್ತವೆ, `TlsStream`, `TlsSplit` ಮತ್ತು `TlsState` ಕರ್ನೆಲ್ ಅನ್‌ಲೋಡ್ ಆದ ನಂತರವೂ ಪೂರ್ಣವಾಗಿ ಉಳಿದಿರುತ್ತವೆ.
- ತಪ್ಪುಗಳ ನಿಖರತೆ: `TlsError::Io` ನೇರವಾಗಿ `hio_trait::IoError` ಅನ್ನು ಹೊತ್ತುಕೊಳ್ಳುತ್ತದೆ; ಅಡಿಪಾಯದ ತಪ್ಪು ವಿಧ ಮತ್ತು ಮೂಲ ಕೋಡ್‌ಗಳು `io::Error` ಗೆ ಮ್ಯಾಪ್ ಆಗುವಾಗ ಕಳೆದುಹೋಗುವುದಿಲ್ಲ, ಪರಿವರ್ತನೆ ಯಾವುದೇ ಆಲೋಕೇಷನ್ ಮಾಡುವುದಿಲ್ಲ.
- ಫುಲ್-ಡುಪ್ಲೆಕ್ಸ್ ವಿಭಜನೆ: `into_split_with` ಕರೆಗಾರರು ಒದಗಿಸಿದ ಕ್ಲೋಚರ್ ಅನ್ನು ಬಳಸಿ ಕನೆಕ್ಷನ್ ಅನ್ನು `TlsReadHalf` ಮತ್ತು `TlsWriteHalf` ಆಗಿ ವಿಭಜಿಸುತ್ತದೆ; ಎರಡೂ `TlsSplit<R, W>` ಗೆ ಡೀರೆಫರೆನ್ಸ್ ಆಗುತ್ತವೆ ಮತ್ತು ಒಂದೇ TLS ಸ್ಟೇಟ್ ಅನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತವೆ, ಪ್ರತಿ ದಿಕ್ಕಿಗೆ ಒಂದು ಸಿಂಗಲ್-ಕೋರ್ ಗೇಟ್ ಇರುವುದರಿಂದ ರೀಡ್ ಮತ್ತು ರೈಟ್ ಒಟ್ಟಿಗೆ ಮುಂದುವರಿಯಬಹುದು. `TlsSplit` ನಲ್ಲಿ `is_ktls_offloaded`, `user_tls_size` ಮತ್ತು `alpn_protocol` ಲಭ್ಯವಿವೆ.

## ಕರ್ನಲ್ ಆಫ್‌ಲೋಡ್‌ನ ನಂತರದ ಅರ್ಥೈಸಿಕೆಗಳು

ರೆಕಾರ್ಡ್ ರಕ್ಷಣೆಯನ್ನು ಕರ್ನಲ್‌ಗೆ ಒಪ್ಪಿಸಿದ ನಂತರ, ಯೂಜರ್-ಸ್ಪೇಸ್ ಯಾವ TLS ರೆಕಾರ್ಡ್‌ಗಳನ್ನೂ ಪಾರ್ಸ್ ಮಾಡುವುದಿಲ್ಲ, ಇದರಿಂದ ಮೂರು ವ್ಯತ್ಯಾಸಗಳು ಉಂಟಾಗುತ್ತವೆ:

- Linux kTLS ಪಾತ್‌ವು 2 ಬೈಟ್‌ಗಳ TLS `close_notify` ಅಲರ್ಟ್ ಅನ್ನು ಗುರುತಿಸಿ ಸಂಸ್ಕರಿಸುತ್ತದೆ; ಎದುರಿನ ಪಕ್ಷದ ಸಾಮಾನ್ಯ ಕ್ಲೋಸ್‌ನಿಂದ ಉಂಟಾಗುವ `EIO` ಅನ್ನು ಸ್ವಚ್ಛವಾಗಿ EOF `Ok(0)` ಆಗಿ ಪರಿವರ್ತಿಸುತ್ತದೆ, ಉಳಿದ ವಾಸ್ತವ `EIO`ಗಳನ್ನು ಉಳಿಸಿಕೊಳ್ಳುತ್ತದೆ; ಸಂಸ್ಕರಿಸದ ಇತರ ಕಂಟ್ರೋಲ್ ರೆಕಾರ್ಡ್‌ಗಳು (ಉದಾ. TLS 1.3 `NewSessionTicket`) ಇನ್ನೂ `EIO` ಮೂಲಕ ಬಹಿರಂಗವಾಗುತ್ತವೆ, ಅನ್‌ಲೋಡ್ ಆದ ಸರ್ವರ್‌ನಲ್ಲಿ ಎದುರಿನ ಪಕ್ಷವು ಸಾಮಾನ್ಯ `recv`/`read` ಬಳಸಿ ಓದಿದರೆ, `send_tls13_tickets = 0` ಆಗಿ ಸೆಟ್ ಮಾಡಬೇಕು.
- ಕರ್ನಲ್ ಸಕ್ರಿಯವಾಗಿ `close_notify` ಕಳುಹಿಸಲು ಸಾಧ್ಯವಿಲ್ಲ; ಆಫ್‌ಲೋಡ್‌ನ ನಂತರ `shutdown` TCP ಏಕಾಂಶ-ಮುಚ್ಚುವಿಕೆಯನ್ನು ಮಾತ್ರ ಮಾಡುತ್ತದೆ.
- KeyUpdate ಮತ್ತು ಸೆಷನ್ ಟಿಕೆಟ್ ಕ್ಯಾಶ್‌ಗಳನ್ನು ಯೂಸರ್-ಸ್ಪೇಸ್ ಸ್ಟೇಟ್‌ಮಷಿನ್ ಜೊತೆಗೆ ಬಿಡುಗಡೆ ಮಾಡಲಾಗುತ್ತದೆ. ಕರ್ನೆಲ್ ರೆಕಾರ್ಡ್‌ಗಳನ್ನು ಡಿಕ್ರಿಪ್ಟ್ ಮಾಡುವುದರಿಂದ `KeyUpdate`, `NewSessionTicket` ಯೂಸರ್-ಸ್ಪೇಸ್‌ಗೆ ಹಿಂದಿರುಗುವುದಿಲ್ಲ, ಮತ್ತು kTLS ನಲ್ಲಿ ಹೊಸ ಕೀಗಳನ್ನು ಇನ್‌ಸ್ಟಾಲ್ ಮಾಡುವ ಇಂಟರ್‌ಫೇಸ್ ಕೂಡ ಇಲ್ಲ; ಆದ್ದರಿಂದ ಅನ್‌ಲೋಡ್ ಆದ ನಂತರದ ಕನೆಕ್ಷನ್‌ಗಳು `KeyUpdate` ಅನ್ನು ಅನುಸರಿಸುವುದಿಲ್ಲ ಮತ್ತು ಕ್ರಿಪ್ಟೋ ಸ್ವೀಟ್‌ಗಳ ಗೌಪ್ಯತಾ ಮಿತಿಯನ್ನು ಟ್ರ್ಯಾಕ್ ಮಾಡುವುದಿಲ್ಲ; ದೀರ್ಘಕಾಲದ ಕನೆಕ್ಷನ್‌ಗಳು ಈ ಮಿತಿ ತಲುಪುವ ಮೊದಲು ಸ್ವತಃ ಮರುನಿರ್ಮಾಣ ಮಾಡಬೇಕು ಅಥವಾ ಯೂಸರ್-ಸ್ಪೇಸ್ TLS ನಲ್ಲೇ ಉಳಿಸಿಕೊಳ್ಳಬೇಕು.

## ಫೈಲ್ ವಿನ್ಯಾಸ

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ಮತ್ತು `KtlsState`. ಕಾರ್ಯದ ಆಧಾರದ ಮೇಲೆ ಇವುಗಳನ್ನು `connector.rs` (ಕ್ಲೈಂಟ್ ಮತ್ತು ಸರ್ವರ್ ಎಂಟ್ರಿಪಾಯಿಂಟ್‌ಗಳು), `state.rs` (ಸ್ಟೇಟ್‌ಮಷಿನ್ ಮತ್ತು ರೆಕಾರ್ಡ್ ವಿಂಡೋ), `record/` (ರೆಕಾರ್ಡ್ ಎನ್/ಡಿಕ್ರಿಪ್ಷನ್: `mod.rs` ಡಿಸ್ಪ್ಯಾಚ್, `decrypt.rs` ಡಿಕ್ರಿಪ್ಷನ್, `encrypt.rs` ಎನ್‌ಕ್ರಿಪ್ಷನ್), `drive.rs` (ಟ್ರಾನ್ಸ್‌ಮಿಷನ್ ಡ್ರೈವರ್), `rw.rs` (ರೀಡ್/ರೈಟ್ ಟ್ರಾನ್ಸ್‌ಫರ್), `handshake.rs` (ಹ್ಯಾಂಡ್‌ಶೇಕ್, ರಿಫ್ರೆಶ್ ಮತ್ತು ಕ್ಲೋಸ್), `split.rs` (`TlsSplit` ಮತ್ತು ರೀಡ್/ರೈಟ್ ಹಾಫ್‌ಗಳು), `sni.rs` (ಇನ್‌ಕ್ರಿಮೆಂಟಲ್ ClientHello SNI ಸ್ನಿಫಿಂಗ್ ಮತ್ತು ಸ್ಲೈಸ್ ಪಾರ್ಸರ್), `ktls.rs` (ಕರ್ನೆಲ್ ಅನ್‌ಲೋಡ್), `idle.rs` (`TlsState` ಮತ್ತು ಅಟ್ಯಾಚ್/ಡಿಟ್ಯಾಚ್ ಎಂಟ್ರಿಪಾಯಿಂಟ್‌ಗಳು) ಎಂದು ವಿಭಜಿಸಲಾಗಿದೆ.
- `src/ktls.rs`: ಟ್ರಾಫಿಕ್ ಕೀಗಳನ್ನು `KtlsKey` ಗೆ ಪರಿವರ್ತಿಸುವ ಶುದ್ಧ Rust ಕೋಡ್; ಅನ್‌ಲೋಡ್ ಪತ್ತೆಹಚ್ಚುವಿಕೆ ಮತ್ತು ಸಾಕೆಟ್ ಇನ್‌ಸ್ಟಾಲೇಷನ್‌ಗಳು `AsKtlsFd` ಟ್ರಾನ್ಸ್‌ಮಿಷನ್ ಕಾನ್ಟ್ರಾಕ್ಟ್‌ಗೆ ಸೇರಿದ್ದು, ಈ crate ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಪ್ಯಾಕೇಜ್‌ಗಳಿಗೆ ಹೆಸರು ನೀಡುವುದಿಲ್ಲ.
- `src/error.rs`: `TlsError` ಮತ್ತು `io::Error` ಗೆ ಮ್ಯಾಪಿಂಗ್; `Io` ವೇರಿಯಂಟ್ `hio_trait::IoError` ಅನ್ನು ಯಥಾವತ್ತಾಗಿ ಸಂಗ್ರಹಿಸಿಡುತ್ತದೆ.
- `examples/tls_echo.rs`: ಹ್ಯಾಂಡ್‌ಶೇಕ್, ಎಕೋ ಮತ್ತು ಕ್ಲೋಸ್‌ಗಳ ಸಂಪೂರ್ಣ ಪ್ರದರ್ಶನ; `examples/sni_resolver.rs`: SNI ರೆಸಲ್ವರ್ ಕಾಲ್‌ಬ್ಯಾಕ್ ಮೂಲಕ ಕಾನ್ಫಿಗರೇಷನ್ ಒದಗಿಸುವ ಹ್ಯಾಂಡ್‌ಶೇಕ್‌ನ ಪ್ರದರ್ಶನ.

## ಬಳಕೆ ಮತ್ತು ಇಂಟರ್‌ಫೇಸ್‌ಗಳು

ಕ್ಲೈಂಟ್‌ಗಳು `TlsConnector::connect` ಅನ್ನು ಬಳಸುತ್ತವೆ, ಸರ್ವರ್‌ಗಳು `TlsAcceptor::accept` ಅನ್ನು ಬಳಸುತ್ತವೆ; ಎರಡೂ `TlsIo` ಅನ್ನು ಅನುಷ್ಠಾನಗೊಳಿಸುವ ಯಾವುದೇ ಸ್ಟ್ರೀಮ್ ಅನ್ನು ಸ್ವೀಕರಿಸಬಹುದು ಮತ್ತು ಕ್ಲೋನ್ ಮಾಡಬಹುದು; ನಿರ್ಮಾಣ ಸಮಯದಲ್ಲಿ ನೀಡಿದ `Rc<BufPool>` ಪ್ರತಿ ಸ್ಟ್ರೀಮ್‌ಗೆ ವಿಂಡೋವನ್ನು ಒದಗಿಸುತ್ತದೆ, ಇದು ಮುಖ್ಯ ಬಫರ್‌ಗಳೊಂದಿಗೆ ಒಂದೇ 1 Hz ರಿಸೈಕ್ಲಿಂಗ್ ವ್ಯವಸ್ಥೆಯನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತದೆ.

`TlsIo` ಸಾಮಾನ್ಯ ಬಿಲ್ಡ್‌ನಲ್ಲಿ `AsyncReadRentVec + AsyncWriteRentVec` ಗೆ ಸಮಾನವಾಗಿದೆ; Linux ನಲ್ಲಿ `ktls` ಸಕ್ರಿಯವಾಗಿದ್ದರೆ, `AsKtlsFd` ಕೂಡ ಅಗತ್ಯವಾಗುತ್ತದೆ. `TlsStream::get_ref` ಅಡಿಪಾಯದ ಟ್ರಾನ್ಸ್‌ಮಿಷನ್ ಅನ್ನು ಬೋರೋ ಮಾಡುತ್ತದೆ.

ಸೆರ್ಟಿಫಿಕೇಟ್ SNI ಬದಲಾವಣೆಗೆ ತಕ್ಕಂತೆ ಬದಲಾಗುವಾಗ `TlsAcceptor::accept_with_resolver` ಬಳಸಿ. ಇದು ಮೊದಲ ClientHello ಅನ್ನು ಪೂಲ್‌ಡ್ ಬ್ಲಾಕ್‌ಗೆ ಓದುಕೊಳ್ಳುತ್ತದೆ, ಕ್ಲೈಂಟ್ ನೀಡಿದ ಹೋಸ್ಟ್‌ನೇಮ್‌ನಿಂದ ರಿಜೋಲ್ವರ್ ಕಾಲ್ಬ್ಯಾಕ್ ಅನ್ನು ಕಾಯುತ್ತದೆ, ನಂತರ ಅದೇ ಬ್ಲಾಕ್ ಅನ್ನು ಹ್ಯಾಂಡ್‌ಶೇಕ್‌ಗೆ ನೀಡುತ್ತದೆ, ಆದ್ದರಿಂದ ಸಂದೇಶದ ಮರು-ಓದು ಸಂಭವಿಸುವುದಿಲ್ಲ. ಕಾಲ್ಬ್ಯಾಕ್ `None` ಹಿಂತಿರುಗಿಸಿದಾಗ ಸಂಪರ್ಕವನ್ನು `TlsError::NoCertificate` ನಿಂದ ಮುಗಿಸಲಾಗುತ್ತದೆ.

ಕೆಳಗಿನ ಉದಾಹರಣೆ `examples/sni_resolver.rs` ಗೆ ಸಂಬಂಧಿಸಿದೆ:

```rust
//! ಒಂದು ಸಿಮ್ಯುಲೇಟೆಡ್ TLS ಸಂಪರ್ಕದ SNI ಯಿಂದ ಸರ್ವರ್ ಕಾನ್ಫಿಗರೇಷನ್ ಪಾರ್ಸಿಂಗ್ ಮಾಡುವುದು.
//!
//! ಸೆರ್ಟಿಫಿಕೇಟ್ ಪ್ರೊಸೆಸ್‌ನಲ್ಲಿ ಜನರೇಟ್ ಮಾಡಲಾಗುತ್ತದೆ, ರಿಜೋಲ್ವರ್ ಕಾಲ್ಬ್ಯಾಕ್ ಕ್ಲೈಂಟ್ ನೀಡಿದ ಹೋಸ್ಟ್‌ನೇಮ್ ನೋಡುತ್ತದೆ, ಸರ್ವರ್ ಒಂದು ಪೇಲೋಡ್ ಓದಿ
//! ಸಂಪರ್ಕವನ್ನು ಮುಚ್ಚುತ್ತದೆ. ಪೂರ್ಣ ಪ್ರಕ್ರಿಯೆ ಡೀಟರ್‌ಮಿನಿಸ್ಟಿಕ್ ಮೆಮೊರಿ ಬ್ಯಾಕೆಂಡ್‌ನಲ್ಲಿ ಚಲಿಸುತ್ತದೆ.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// ಸೆಲ್‌f-ಸೈನ್ಡ್ ಸೆರ್ಟಿಫಿಕೇಟ್‌ನಲ್ಲಿರುವ ಸರ್ವರ್ ನಾಮ.
const SERVER_NAME: &str = "tenant.example.com";

/// ಕ್ಲೈಂಟ್ ಕಳುಹಿಸಿದ ಬೈಟ್‌ಗಳು.
const PAYLOAD: &[u8] = b"ping";

/// ಅದೇ ಸೆಲ್‌f-ಸೈನ್ಡ್ ಸೆರ್ಟಿಫಿಕೇಟ್‌ನ ಕ್ಲೈಂಟ್ ಮತ್ತು ಸರ್ವರ್ ಕಾನ್ಫಿಗರೇಷನ್ ಸೃಷ್ಟಿಸುವುದು.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let client_pool = Rc::clone(&pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = TlsAcceptor::accept_with_resolver(&pool, stream, async |sni| {
        assert_eq!(sni, Some(SERVER_NAME), "the client presented a host name");
        Some(server_cfg.clone())
      })
      .await?;
      let (res, _payload) = tls.read_exact(vec![0u8; PAYLOAD.len()]).await;
      res?;
      println!("resolved {SERVER_NAME} from SNI");
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(())
    });

    let stream = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true))
      .connect(addr)
      .await?;
    let mut tls = TlsConnector::new(client_cfg, client_pool)
      .connect(SERVER_NAME, stream)
      .await?;
    let (res, _sent) = tls.write_all(PAYLOAD.to_vec()).await;
    res?;
    tls.shutdown().await?;
    server.await??;
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

`parse_client_hello_sni` ಒಂದೇ ಸ್ಲೈಸ್ ಪಾರ್ಸರ್ ಅನ್ನು ಪ್ರದರ್ಶಿಸುತ್ತದೆ, QUIC ನ `CRYPTO` ಸ್ಟ್ರೀಮ್ ಮರುಬಳಕೆಗಾಗಿ: ClientHello ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಬಾಡಿ (ಒಂದು ಬೈಟ್ ಪ್ರಕಾರ ಮತ್ತು ಮೂರು ಬೈಟ್ ಉದ್ದವಿಲ್ಲದೆ) ನುಸುಿಸಿ, ಮೊದಲ DNS ನಾಮ ಓದಿ.

ಕ್ಯಾಶ್ ಕಾರ್ಯತಂತ್ರ ಕರೆಯುವವರ ಆದ್ಯತೆ, [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ಈ ಹೂಕ್‌ನ ಮೇಲೆ ಒಂದೇ-ಕೋರ್ ಸೆರ್ಟಿಫಿಕೇಟ್ ಕ್ಯಾಶ್ ನೀಡುತ್ತದೆ.

ಕರ್ನಲ್ ಆಫ್‌ಲೋಡ್ ಅನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಲು, ಮೊದಲು ಕೀ ನಡಹಿಕೆಯನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಿ, ನಂತರ Linux ಬೀಲ್ಡ್‌ನಲ್ಲಿ `ktls` ಫೀಚರ್‌ ಅನ್ನು ಸಕ್ರಿಯಗೊಳಿಸಿ:

```rust
use std::sync::Arc;

use hio_tls::SecretExtract;

let mut cfg = rustls::ClientConfig::builder_with_provider(Arc::new(
  rustls_graviola_quic::default_provider(),
))
.with_safe_default_protocol_versions()
.expect("safe protocol versions")
.with_root_certificates(root_store)
.with_no_client_auth();
cfg.enable_secret_extraction();
```

## ಕರ್ನೆಲ್ ಆಫ್‌ಲೋಡ್ ಸ್ಥಿತಿ

`TlsStream::ktls_state()` ಈ ಸಂಪರ್ಕ ಯಾವ ಹಂತಕ್ಕೆ ತಲುಪಿದೆ ಎಂಬುದನ್ನು ನೀಡುತ್ತದೆ, `is_ktls_offloaded()` ಎಂದರೆ `ktls_state() == KtlsState::Offloaded` ಎಂದು ಅರ್ಥ:

- `Unsupported`: ಇನ್ನೂ ಯೂಸರ್-ಮೋಡ್ TLS — ಬಿಲ್ಡ್‌ನಲ್ಲಿ `ktls` ಇಲ್ಲ, ಟ್ರಾನ್ಸ್‌ಫರ್ ಬೇರ್ ಡಿಸಕ್ರಿಪ್ಟರ್ ಹಿಡಿಯಲು ಸಾಧ್ಯವಿಲ್ಲ, ಕರ್ನಲ್‌ನಲ್ಲಿ `tls` ಮೋಡ್ಯೂಲ್ ಇಲ್ಲ, ಅಥವಾ ಯೂಸರ್-ಮೋಡ್ ಸ್ಟೇಟ್ ಮಷಿನ್ ಇನ್ನೂ ಖಾಲಿ ಮಾಡದ ರೆಕಾರ್ಡ್‌ಗಳನ್ನು ಹೊಂದಿದ್ದರೆ;
- `CipherUnsupported`: ಕೂಲಾಹಸ ಮಾಡಿದ ಸಿಫರ್ ಸುಟ್‌ಗೆ ಕರ್ನಲ್ ರೆಕಾರ್ಡ್ ರೂಪ ಇಲ್ಲ, ಕರ್ನಲ್ ಇತರ ಸುಟ್‌ಗಳನ್ನು ಆಫ್‌ಲೋಡ್ ಮಾಡಬಲ್ಲದರೂ ಯೂಸರ್-ಮೋಡ್‌ನಲ್ಲೇ ಉಳಿಯುತ್ತದೆ;
- `Offloaded`: ಕರ್ನಲ್ ರೆಕಾರ್ಡ್ ರಕ್ಷಣೆಯನ್ನು ಹೊಂದಿಕೊಳ್ಳುತ್ತದೆ, ಯೂಸರ್-ಮೋಡ್ ಸ್ಟೇಟ್ ಮಷಿನ್ ಬಿಡುಗಡೆ ಮಾಡಲಾಗಿದೆ;
- `Failed`: ಕೀ ಹ್ಯಾಂಡ್‌ಆಫ್ ಯೂಸರ್-ಮೋಡ್ ಸ್ಟೇಟ್ ಮಷಿನ್‌ನ್ನು ತೆಗೆದುಕೊಂಡಿತು ಆದರೆ ಸ್ಥಾಪನೆ ವಿಫಲವಾಯಿತು, ಸಂಪರ್ಕ ಇನ್ನು `ConnectionAborted` ದೋಷದಿಂದ ನಡೆಯುತ್ತದೆ.

`hio_trait::Cap::ktls` "ಕಂಪೈಲ್-ಟೈಮ್ ಮತ್ತು ಪ್ರೋಬ್-ಟೈಮ್ ಲಭ್ಯ" ಎಂದು ವಿವರಿಸುತ್ತದೆ, `KtlsState` "ಈ ಸ್ಟ್ರೀಮ್ ನಿಜವಾಗಿ ಯಾವ ಹಂತಕ್ಕೆ ತಲುಪಿದೆ" ಎಂದು ವಿವರಿಸುತ್ತದೆ, ಇವೆರಡನ್ನೂ ಮಿಶ್ರಿಸಬೇಡಿ. `USER_TLS_SIZE` ಒಂದು ಯೂಸರ್-ಮೋಡ್ ಸಂಪರ್ಕ ಸ್ಟೇಟ್ ಮಷಿನ್‌ನ ಬೈಟ್ ಮಿತಿ, `user_tls_size` ಆ ಸ್ಟ್ರೀಮ್‌ನ ಪ್ರಸ್ತುತ ಬಳಕೆಯನ್ನು ಸೂಚಿಸುತ್ತದೆ, ಆಫ್‌ಲೋಡ್ ಅನಂತರ 0.

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ಮತ್ತು `ktls_key_of_raw` rustls ಆವೃತ್ತಿ, ಸಿಫರ್ ಸುಟ್ ಮತ್ತು ಟ್ರಾಫಿಕ್ ಕೀಯಿಂದ kTLS ಪ್ರತಿನಿಧಿಕೆಯ ಪರಿವರ್ತನೆಯನ್ನು ಪ್ರದರ್ಶಿಸುತ್ತವೆ; ಇವು ಕನ್ಸ್ಟ್ರಕ್ಟರ್ ಡ್ರೈವರ್ ಬದಿಯ ಸ್ಥಾಪನೆ ಪ್ಯಾರಾಮೀಟರ್‌ಗಳನ್ನು ಬಳಸುವಾಗ ಮಾತ್ರ ಬಳಕೆಯಾಗುತ್ತವೆ.

rustls ಸಂರಚನೆಯಲ್ಲಿ `alpn_protocols` ಅನ್ನು ಹೊಂದಿಸಿದ ನಂತರ, ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಮುಗಿದಾಗ ಮುತಾಲಿಕೆ ಫಲಿತಾಂಶವನ್ನು ಪ್ರಶ್ನಿಸಬಹುದು:

```rust
let proto = tls.alpn_protocol();
```

## ಓದು/ಬರಹ ವಿಭಜನೆ

ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಮುಗಿದ ನಂತರ `TlsStream` ಅನ್ನು ಎರಡು ಅರ್ಧಗಳಾಗಿ ವಿಭಜಿಸಬಹುದು, ಓದು ಮತ್ತು ಬರಹ ಪ್ರತ್ಯೇಕವಾಗಿ ಮುಂದುವರಿಯಲು:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ಒಂದೇ `FnOnce(S) -> (R, W)` ಅನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ, ಆದ್ದರಿಂದ TLS ಪದರವು ನಿರ್ದಿಷ್ಟ ಸಾಕೆಟ್ ಪ್ರಕಾರದ ಮೇಲೆ ಅವಲಂಬಿತವಲ್ಲ; ಟ್ರಾನ್ಸ್‌ಪೋರ್ಟ್ ಅನ್ನು ವಿಭಜಿಸಲು ಸಾಧ್ಯವಿರುವ ಯಾವುದೇ ಕ್ಲೋಜರ್‌ ವರ್ತಿಸುತ್ತದೆ.

ಎರಡು ಅರ್ಧಗಳು TLS ಸ್ಥಿತಿಯನ್ನು ಮತ್ತು ಎರಡೂ ದಿಕ್ಕುಗಳ ಏಕ-ಕೋರ್ ಲಾಕ್‌ಗಳನ್ನು ಪಾಲಿಸುತ್ತವೆ: ಸಿಸ್ಟ್‌ಟೆಕ್ಸ್ಟ್ ಓದುವಿಕೆ ಓದು ಲಾಕ್‌ ಅನ್ನು ಮಾತ್ರ ಅಲವಾಯಿಸುತ್ತದೆ, ರೆಕಾರ್ಡ್ ಕಳುಹಿಸುವಿಕೆ ಬರಹ ಲಾಕ್‌ ಅನ್ನು ಮಾತ್ರ ಅಲವಾಯಿಸುತ್ತದೆ; ಒಂದು ತುದಿ ನೆಟ್‌ವರ್ಕ್‌ಗೆ ಕಾಯುತ್ತಿರುವಾಗ ಇನ್ನೊಂದು ತುದಿ ಆಗಿ ಕಳುಹಿಸಬಹುದು. ಪ್ರತಿ ಅರ್ಧವೂ `is_ktls_offloaded`, `user_tls_size`, ಮತ್ತು `alpn_protocol` ಅನ್ನು ಒದಗಿಸುತ್ತದೆ. ವಿಭಜನೆಯ ನಂತರದ ALPN ಒಂದು ಬೈಟ್ ಕ್ಯಾಶ್‌ ನಿಂದ ಉತ್ತರಿಸಲ್ಪಡುತ್ತದೆ; `h2`, `http/1.1` ಅಥವಾ ಹೊರತುಪಟ್ಟ ಪ್ರೋಟೋಕಾಲ್‌ಗಳು ವಿಭಜನೆ ಮೊದಲು `TlsStream` ದಿಂದ ಮಾತ್ರ ವರದಿ ಮಾಡಲ್ಪಡುತ್ತವೆ.

ಕೆಳಗಿನ ಸಂಪೂರ್ಣ ಚಾಲನಾ ಪ್ರಯೋಗ `examples/tls_echo.rs` ಗೆ ಸಂಬಂಧಿಸಿದೆ:

```rust
//! TLS ಲಿಸ್ಟನರ್ ಮತ್ತು TLS ಕ್ಲೈಂಟ್‌ನ ಮೂಲಕ ಒಂದು ಪೇಲೋಡ್ ಇಕೋ ಮಾಡುವುದು.
//!
//! ಪ್ರೋಗ್ರಾಮ್ ಡೀಟರ್‌ಮಿನಿಸ್ಟಿಕ್ ಮೆಮೊರಿ ಬ್ಯಾಕೆಂಡ್‌ನಲ್ಲಿ ಚಲಿಸುತ್ತದೆ: ಸೆರ್ಟಿಫಿಕೇಟ್ ಪ್ರೊಸೆಸ್‌ನಲ್ಲಿ ಜನರೇಟ್, ಎರಡೂ ತುದಿಗಳ ಹ್ಯಾಂಡ್‌ಶೇಕ್ ಒಂದೇ-ಕೋರ್ ಇಕ್ಸಿಕ್ಯೂಟರ್
//! ಪೋಲಿಂಗ್ ಮೂಲಕ ಮುಂದುವರಿಸಲಾಗುತ್ತದೆ, ಆದ್ದರಿಂದ ಮುದರಿಕೆ ಮಾಡಿದ ಪೇಲೋಡ್ ಉದ್ದ ಯಾವ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್‌ನಲ್ಲಿಯೂ ಒಂದೇ ಆಗಿರುತ್ತದೆ.

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
use std::sync::Arc;
use std::{net::Ipv4Addr, rc::Rc};

use hio_buf::{ReadRentExt, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{TcpListener, TcpSock};
use hio_tls::{TlsAcceptor, TlsConnector};
use hio_trait::{AsyncReadRent, AsyncWriteRent, Domain, DriverCfg, IoError, SockCfg};
use rustls::{
  ClientConfig, RootCertStore, ServerConfig,
  pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer},
};
use rustls_graviola_quic::default_provider;

/// ಸೆಲ್‌f-ಸೈನ್ಡ್ ಸೆರ್ಟಿಫಿಕೇಟ್‌ನಲ್ಲಿರುವ ಸರ್ವರ್ ನಾಮ.
const SERVER_NAME: &str = "localhost";

/// ಕ್ಲೈಂಟ್ ಕಳುಹಿಸಿ ಇಕೋ ಮಾಡಲು ನಿರೀಕ್ಷಿಸುವ ಬೈಟ್‌ಗಳ ಸಂಖ್ಯೆ.
const PAYLOAD_LEN: usize = 64 * 1024;

/// ಅದೇ ಸೆಲ್‌f-ಸೈನ್ಡ್ ಸೆರ್ಟಿಫಿಕೇಟ್‌ನ ಕ್ಲೈಂಟ್ ಮತ್ತು ಸರ್ವರ್ ಕಾನ್ಫಿಗರೇಷನ್ ಸೃಷ್ಟಿಸುವುದು.
#[expect(
  clippy::disallowed_types,
  reason = "rustls requires Arc for shared TLS config"
)]
fn pair_cfg() -> (Arc<ClientConfig>, Arc<ServerConfig>) {
  let cert_der = CertificateDer::from(hio_fixture::LOCALHOST_CERT_DER);
  let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(hio_fixture::KEY_DER));
  let mut root_store = RootCertStore::empty();
  root_store.add(cert_der.clone()).expect("trust anchor");
  let client = ClientConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_root_certificates(root_store)
    .with_no_client_auth();
  let server = ServerConfig::builder_with_provider(Arc::new(default_provider()))
    .with_safe_default_protocol_versions()
    .expect("safe protocol versions")
    .with_no_client_auth()
    .with_single_cert(vec![cert_der], key)
    .expect("server configuration");
  (Arc::new(client), Arc::new(server))
}

fn main() -> Result<(), IoError> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let (client_cfg, server_cfg) = pair_cfg();
  let pool = core.shared_pool();
  let connector = TlsConnector::new(client_cfg, Rc::clone(&pool));
  let acceptor = TlsAcceptor::new(server_cfg, pool);
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // ಸರ್ವರ್ ಒಂದು ಸಂಪರ್ಕವನ್ನು ಸ್ವೀಕರಿಸಿ, ಒಂದು ಪೇಲೋಡ್ ಓದಿ ಮೂಲದಂತೆ ಇಕೋ ಮಾಡುತ್ತದೆ.
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ಕ್ಲೈಂಟ್ ಮೊದಲು ಮುಚ್ಚುತ್ತದೆ; ಆಗವರೆಗೆ ಇಕೋ ಮಾಡಿದ ಡೇಟಾ ಓದಬಹುದಾಗಿದೆ.
      let (res, _end) = tls.read(vec![0u8; 1]).await;
      res?;
      tls.shutdown().await?;
      listener.close().await?;
      Ok::<_, IoError>(PAYLOAD_LEN)
    });

    let bound = TcpSock::with_opt(core, Domain::V4, SockCfg::new().with_nodelay(true));
    let stream = bound.connect(addr).await?;
    let mut tls = connector.connect(SERVER_NAME, stream).await?;
    let (res, _sent) = tls.write_all(vec![b'e'; PAYLOAD_LEN]).await;
    res?;
    let (res, echo) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
    res?;
    assert!(
      echo.iter().all(|&byte| byte == b'e'),
      "the echo changed the payload"
    );
    assert!(!tls.is_ktls_offloaded(), "the mock has no kernel offload");
    println!("echoed {} bytes", echo.len());

    // ಕ್ಲೈಂಟ್‌ನ ಮುಚ್ಚುವಿಕೆ ಸೂಚನೆ ಸರ್ವರ್ ಓಟೆಯನ್ನು ಮುಗಿಸುತ್ತದೆ, ಸರ್ವರ್ ಟ್ರಾನ್ಸ್‌ಫರ್ ಮುಚ್ಚುವ ಮೊದಲು
    // ತನ್ನದೇ ಮುಚ್ಚುವಿಕೆ ಸೂಚನೆಯನ್ನು ಕಳುಹಿಸುತ್ತದೆ.
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## ಪರ್ಫಾರ್ಮನ್ಸ್ ಮೌಲ್ಯಮಾಪನ ವಿವರ

${ ./bench/detail.md }
