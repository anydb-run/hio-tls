# hio_tls

hio ਦੀ TLS ਪਰਤ। ਇਹ [rustls](https://docs.rs/rustls) ਦੀ ਬੱਫਰਹੈਸਟੇਟ ਮਸ਼ੀਨ ਨੂੰ ਸਿੱਧਾ ਚਲਾਉਂਦੀ ਹੈ, ਕਿਸੇ ਵੀ `AsyncReadRentVec + AsyncWriteRentVec` ਸਟ੍ਰੀਮ 'ਤੇ ਚੱਲਦੀ ਹੈ, ਅਤੇ ਹਰ ਕਨੈਕਸ਼ਨ ਲਈ 16 KB ਰੀਸੀਵ/ਸੈਂਡ ਬੱਫਰ ਹਮੇਸ਼ਾ ਮੌਜੂਦ ਨਹੀਂ ਰਹਿੰਦੇ।

ਸਿਫ਼ਰ ਟੈਕਸਟ ਨੂੰ ਇੱਕ ਬੱਫਰ ਪੂਲ ਬਲੌਕ ਵਿੱਚ ਪੜ੍ਹੀ ਜਾਣ 'ਤੇ ਇਹ ਥਾਂ ਹੀ rustls ਨੂੰ ਸੌਂਪਿਆ ਜਾਂਦਾ ਹੈ, ਡੀਕ੍ਰਿਪਟ ਹੋਇਆ ਪਲੇਨਟੈਕਸਟ ਸਿੱਧਾ ਕਾਲਰ ਦੇ ਬੱਫਰ ਵਿੱਚ ਲਿਖਿਆ ਜਾਂਦਾ ਹੈ; ਬਲੌਕ ਇੱਕ ਵਾਰ ਖਤਮ ਹੋਣ 'ਤੇ ਤੁਰੰਤ ਪੂਲ ਵਿੱਚ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਖਾਲੀਆਂ ਕੀਪਅਲਾਈਵ ਕਨੈਕਸ਼ਨਾਂ ਕੋਈ ਬੱਫਰ ਬਲੌਕ ਨਹੀਂ ਆਕ੍ਰਿਤ ਕਰਦੀਆਂ, ਯੂਜ਼ਰ-ਸਪੇਸ ਸਟੇਟ ਮਸ਼ੀਨ ਲਗਭਗ 1.2 KB ਹੈ।

ਡਿਫੌਲਟ ਵਿੱਚ ਖਾਸ ਫੀਚਰ ਸਰਗਰਮ ਨਹੀਂ। Linux 'ਤੇ `ktls` ਚਾਲੂ ਕਰਨ 'ਤੇ, ਹੇਂਡਸ਼ੇਕ ਪੂਰਾ ਹੁੰਦੇ ਹੀ ਰੀਸੀਵ/ਸੈਂਡ ਕੀਜ਼ ਸਿੱਧੀਆਂ ਕੀਰਨੈੱਲ ਨੂੰ ਸੌਂਪ ਦਿੱਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ: ਰਿਕਾਰਡ ਪ੍ਰੋਟੈਕਸ਼ਨ ਸਾਕੇਟ ਦੇ ਅੰਦਰ ਚਲਾਈ ਜਾਂਦੀ ਹੈ, ਯੂਜ਼ਰ-ਮੋਡ TLS ਮੈਮੋਰੀ 0 ਤੱਕ ਘਟਦੀ ਹੈ, `send_file` ਵਰਗੇ ਜ਼ੀਰੋ-ਕਾਪੀ ਸੈਂਡਰ ਸਿੱਧੇ ਤੌਰ 'ਤੇ ਪਹਿਲਾਂ ਤੋਂ ਇਨਕ੍ਰਿਪਟ ਕੀਤੇ ਕਨੈਕਸ਼ਨ 'ਤੇ ਲਾਗੂ ਹੋ ਸਕਦੇ ਹਨ। `ktls_compiled()` ਕੰਪਾਇਲ-ਟਾਈਮ 'ਤੇ ਦੱਸਦੀ ਹੈ ਕਿ ਮੌਜੂਦਾ ਬਿਲਡ ਵਿੱਚ ਇਹ ਸਮਰਥਾ ਹੈ ਜਾਂ ਨਹੀਂ, ਕੀਰਨੈੱਲ ਦੀ ਜਾਂਚ ਨਹੀਂ ਕਰਦੀ।

## ਪ੍ਰੀਫਾਰਮੈਂਸ ਬੈਂਚਮਾਰਕ

${ ./bench.md }

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਬਿਨ੍ਹ ਬੱਫਰ ਵਾਲਾ ਸਟੇਟ ਮਸ਼ੀਨ: ਕਨੈਕਸ਼ਨ ਸਿਰਫ਼ rustls ਦੀ ਸਥਿਤੀ ਅਤੇ ਕੁੰਜੀ ਟੇਬਲ ਰੱਖਦਾ ਹੈ, ਵਧਣਯੋਗ ਰਿਕਾਰਡ ਡੱਬਲ ਬੱਫਰ ਨਹੀਂ ਹੈ।
- ਖਾਲੀ ਸਮੇਂ ਜ਼ੀਰੋ ਆਕ੍ਰਿਤੀ: ਸਿਫ਼ਰ ਵਿੰਡੋ (`rx_buf`) ਅਤੇ ਅਸਮਾਂ ਪਲੇਨਟੈਕਸਟ (`PlainBuf`) ਦੋ ਸੁਤੰਤਰ ਓਨ-ਡਿਮੈਂਡ ਅਲੋਟੇ ਬਲੌਕ ਹਨ, ਹਰੇਕ ਖਾਲੀ ਹੋਣ ਜਾਂ ਖਾਲੀ ਸਮੇਂ `BufPool` ਵਿੱਚ ਤੁਰੰਤ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, `live_block_cnt` 0 'ਤੇ ਵਾਪਸ ਆਉਂਦਾ ਹੈ; ਸਿਫ਼ਰ ਵਿੰਡੋ 4 KB ਤੋਂ ਓਨ-ਡਿਮੈਂਡ ਵਧਦੀ ਹੈ।
- ਰਿਕਾਰਡ-ਪੱਧਰੀ ਸਟ੍ਰੀਮਿੰਗ ਪੜ੍ਹ-ਲਿਖ: ਹਰ ਵਾਰ ਇੱਕ ਰਿਕਾਰਡ ਪੜ੍ਹ ਕੇ ਪ੍ਰੋਸੈਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਵੱਡੇ ਬਫ਼ਰ ਵਿੱਚ ਲਿਖਣ ਵੇਲੇ ਆਪਣੇ ਆਪ ਕਈ ਰਿਕਾਰਡਾਂ ਵਿੱਚ ਵੰਡ ਕੇ ਇੱਕੋ ਕਾਲ ਵਿੱਚ ਵੱਧ ਤੋਂ ਵੱਧ 64 KB ਤੱਕ ਬੈਚ-ਸੈਂਡ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਬੈਚ ਕੀਤੀ ਚਿਫ਼ਰ-ਟੈਕਸਟ ਨੂੰ ਇੱਕ ਪੂਲ ਬਲਾਕ ਵਜੋਂ ਇੱਕੋ `write_all` ਰਾਹੀਂ ਲਿਖਿਆ ਜਾਂਦਾ ਹੈ, ਜਦਕਿ ਛੋਟੇ ਬਫ਼ਰ ਦੀ ਬਚੀ ਹੋਈ ਪਲੇਨ-ਟੈਕਸਟ ਅਗਲੀ ਪੜ੍ਹਾਈ ਤੱਕ ਅਸਥਾਈ ਤੌਰ ’ਤੇ ਸੰਭਾਲੀ ਜਾਂਦੀ ਹੈ; ਜਦੋਂ ਅਸਥਾਈ ਸਟੋਰੇਜ ਵਿੰਡੋ ਵੀ ਭਰ ਜਾਂਦੀ ਹੈ, rustls ਵਿੱਚ ਪਹਿਲਾਂ ਹੀ ਡੀਕ੍ਰਿਪਟ ਹੋਏ ਰਿਕਾਰਡ ਵੀ ਅਗਲੀ ਪੜ੍ਹਾਈ ਤੱਕ ਉਡੀਕਦੇ ਰਹਿੰਦੇ ਹਨ ਅਤੇ ਟ੍ਰਾਂਸਮਿਸ਼ਨ ਦੀ ਉਡੀਕ ਕਰਨ ਲਈ ਉਨ੍ਹਾਂ ਨੂੰ ਅੱਗੇ ਨਹੀਂ ਵਧਾਇਆ ਜਾਂਦਾ।
- ਸਾਫ਼ ਅਰਧ-ਬੰਦ: ਯੂਜ਼ਰ-ਸਪੇਸ ਰਾਹ ਦਾ `shutdown` ਪਹਿਲਾਂ `close_notify` ਭੇਜਦਾ ਹੈ ਅਤੇ ਫਿਰ ਹੇਠਲੇ ਲੇਵਲ 'ਤੇ ਲਿਖਣ ਦੀ ਦਿਸ਼ਾ ਬੰਦ ਕਰਦਾ ਹੈ; ਵਿਰੋਧੀ ਪਾਰਸ਼ ਬੰਦ ਕਰਨ 'ਤੇ ਪਾਠ 0 ਮੁੜਦਾ ਹੈ, ਟ੍ਰੰਕੇਟ ਹੋਇਆ ਤਾਂ `UnexpectedEof` ਰਿਪੋਰਟ ਹੁੰਦਾ ਹੈ।
- ਕੀਰਨੈੱਲ ਓਫਲੋਡ: `ktls` ਫੀਚਰ 'ਤੇ ਟ੍ਰਾਂਸਫਰ ਦੀ `AsKtlsFd` ਰਿਪੋਰਟ ਕਰਦੀ ਹੈ `ktls_supported()` ਅਤੇ ਨੇਅਰ ਡਿਸਕ੍ਰਿਪਟਰ; ਹੇਂਡਸ਼ੇਕ ਪੂਰਾ ਹੋਣ ਅਤੇ ਕੋਈ ਬਾਕੀ ਡੇਟਾ ਨਾ ਹੋਣ 'ਤੇ ਕੀਜ਼ ਡ੍ਰਾਈਵਰ ਦੇ `install_ktls` ਨੂੰ ਸੌਂਪੀ ਜਾਂਦੀ ਹੈ, ਜੋ kTLS ਲਾਗੂ ਕਰਦਾ ਹੈ। ਟ੍ਰਾਂਸਫਰ ਜਾਂ ਕੀਰਨੈੱਲ ਸਪੋਰਟ ਨਾ ਕਰਦੇ ਤਾਂ ਬੇਸੂਤ ਨਾਲ ਯੂਜ਼ਰ-ਸਪੇਸ ਵਿੱਚ ਰਹਿੰਦਾ ਹੈ। ਇਹ crate `hio_linux_sys` 'ਤੇ ਸਿੱਧਾ ਨਿਰਭਰ ਨਹੀਂ ਹੈ।
- ਪਾਸ-ਥਰੋ ਅਤੇ ਜ਼ੀਰੋ ਕੱਪਲਿੰਗ: `TlsStream` `AsDriverSock` ਨੂੰ ਫਾਰਵਰਡ ਕਰਦਾ ਹੈ, `hio_fs::send_file` ਸਿੱਧਾ TLS ਸਟ੍ਰੀਮ 'ਤੇ ਲਿਖ ਸਕਦਾ ਹੈ; ਇਹ crate ਆਈਡਲ ਬੈਟਚ-ਲਿਸਨਿੰਗ ਫੀਚਰ 'ਤੇ ਸਿੱਧਾ ਕੱਪਲਡ ਨਹੀਂ ਹੈ, ਕਾਲਰ ਆਈਡਲ ਸਮੇਂ 'ਤੇ `into_parts` / `from_parts` ਰਾਹੀਂ ਬੇਸ `TcpStream` ਅਤੇ `TlsState` ਵਾਪਸ ਲੈ ਸਕਦਾ ਹੈ ਅਤੇ ਉਹਨਾਂ ਨੂੰ `hio_tcp::idle::IdleTcpSet` ਦੇ ਖਾਤੇ 'ਤੇ ਛੋਡ ਸਕਦਾ ਹੈ।
- ALPN ਨੀਗੋਸ਼ੀਏਸ਼ਨ: `alpn_protocol` ਹੇਂਡਸ਼ੇਕ ਵਿੱਚ ਚੁਣੇ ਗਏ ਐਪਲੀਕੇਸ਼ਨ ਪ੍ਰੋਟੋਕੋਲ ਵਾਪਸ ਕਰਦੀ ਹੈ; 16 ਬਾਈਟ ਕੰਪੈਕਟ ਸਟੋਰੇਜ਼ ਵਿੱਚ ਮਾਮੂਲੀ ਅਤੇ 14 ਬਾਈਟ ਤੋਂ ਘੱਟ ਕਸਟਮ ਪ੍ਰੋਟੋਕੋਲ ਇਨਲਾਈਨ ਹੁੰਦੇ ਹਨ, ਲੰਮੇ ਪ੍ਰੋਟੋਕੋਲ ਆਪਣੇ-ਆਪ ਸੁਲੇਜ਼ਾ ਬੋਕਸ ਸਟੋਰੇਜ਼ 'ਤੇ ਵਾਪਸ ਜਾਂਦੇ ਹਨ, `TlsStream`, `TlsSplit` ਅਤੇ `TlsState` ਕੀਰਨੈੱਲ ਓਫਲੋਡ ਤੋਂ ਬਾਅਦ ਵੀ ਪੂਰੇ ਰਹਿੰਦੇ ਹਨ।
- ਏਰਰ ਫਾਈਡਲਟੀ: `TlsError::Io` ਸਿੱਧਾ `hio_trait::IoError` ਲਿਾਂਦੀ ਹੈ, ਬੇਸ ਏਰਰ ਕਿਸਮ ਅਤੇ ਮੂਲ ਕੋਡ `io::Error` 'ਤੇ ਮੈਪ ਕਰਦੇ ਸਮੇਂ ਨਹੀਂ ਗੁੰਦੇ, ਟਰਾਂਸਫਰਮੇਸ਼ਨ ਵਿੱਚ ਕੋਈ ਅਲੋਕੇਸ਼ਨ ਨਹੀਂ ਹੁੰਦੀ।
- ਫੁੱਲ-ਡਿਊਪਲੈਕਸ ਸਪਲਿਟ: `into_split_with` ਕਾਲਰ ਵੱਲੋਂ ਦਿੱਤੇ ਗਏ ਕਲੋਜ਼ਰ ਨਾਲ ਕਨੈਕਸ਼ਨ ਨੂੰ `TlsReadHalf` ਅਤੇ `TlsWriteHalf` ਵਿੱਚ ਵੰਡਦੀ ਹੈ; ਦੋਵੇਂ `TlsSplit<R, W>` 'ਤੇ ਡਿਫ-ਰਿਫਰੈਂਸ ਕਰਦੇ ਹਨ, ਇੱਕੋ TLS ਸਟੇਟ ਸਾਂਝੀ ਹੈ, ਹਰ ਦਿਸ਼ਾ 'ਤੇ ਇੱਕ ਸਿੰਗਲ ਕੋਅ ਲਾਕ, ਰਿਡ ਅਤੇ ਰਾਈਟ ਇੱਕੋ ਸਮੇਂ ਚੱਲ ਸਕਦੇ ਹਨ। `TlsSplit` `is_ktls_offloaded`, `user_tls_size` ਅਤੇ `alpn_protocol` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

## ਕਰਨਲ ਅਫਲੋਡ ਬਾਅਦ ਦੇ ਅਰਥ

ਰਿਕਾਰਡ ਸੁਰੱਖਿਆ ਕਰਨਲ ਨੂੰ ਸੌਂਪਣ 'ਤੇ, ਯੂਜ਼ਰ-ਸਪੇਸ ਫਿਰ ਕੋਈ ਵੀ TLS ਰਿਕਾਰਡ ਪਾਰਸ ਨਹੀਂ ਕਰਦਾ, ਜਿਸ ਨਾਲ ਤਿੰਨ ਫਰਕ ਦਿਖਦੇ ਹਨ:

- Linux kTLS ਪਾਥ 2 ਬਾਈਟ TLS `close_notify` ਅਲਾਰਟ ਪਛਾਣ ਕਰਦਾ ਹੈ ਅਤੇ ਉਸਨੂੰ ਉਪਯੋਗ ਕਰਦਾ ਹੈ, ਵਿਰੁੱਧ ਧਰੋਂ ਦੇ ਨਾਰਮਲ ਕਲੋਜ਼ ਕਾਰਨ ਹੋਏ `EIO` ਨੂੰ ਸਾਫ਼ ਤੌਰ 'ਤੇ EOF `Ok(0)` ਵਿੱਚ ਬਦਲਦਾ ਹੈ ਅਤੇ ਬਾਕੀ ਅਸਲੀ `EIO` ਨੂੰ ਰੱਖਦਾ ਹੈ; ਬਾਕੀ ਪ੍ਰੋਸੈਸ ਕੀਤੇ ਨਹੀਂ ਗਏ ਕੰਟਰੋਲ ਰਿਕਾਰਡ (ਜਿਵੇਂ TLS 1.3 `NewSessionTicket`) ਅਜੇ ਵੀ `EIO` ਰਾਹੀਂ ਖੁੱਲ੍ਹੇ ਰਹਿੰਦੇ ਹਨ, ਓਫਲੋਡ ਤੋਂ ਬਾਅਦ ਸਰਵਰ ਜੇਕਰ ਵਿਰੁੱਧ ਧਰੋਂ ਰਾਵ `recv`/`read` ਰਾਹੀਂ ਪੜ੍ਹੇ, ਤਾਂ `send_tls13_tickets = 0` ਸੈੱਟ ਕਰਨਾ ਚਾਹੀਦਾ ਹੈ।
- ਕਰਨਲ ਆਪ-ਸੰਗਤ ਰਾਹੀਂ `close_notify` ਨਹੀਂ ਭੇਜ ਸਕਦਾ, ਅਫਲੋਡ ਬਾਅਦ `shutdown` ਸਿਰਫ਼ TCP ਅਰਧ-ਬੰਦ ਕਰਦਾ ਹੈ।
- KeyUpdate ਅਤੇ ਸੈਸ਼ਨ ਟਿਕਟ ਕੈਸ਼ ਯੂਜ਼ਰ-ਸਪੇਸ ਸਟੇਟ ਮਸ਼ੀਨ ਨਾਲ ਸਾਂਝੇ ਤੌਰ 'ਤੇ ਰਿਲੀਜ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ। ਕੀਰਨੈੱਲ ਡੀਕ੍ਰਿਪਟ ਰਿਕਾਰਡ ਕਰਦਾ ਹੈ, `KeyUpdate`, `NewSessionTicket` ਯੂਜ਼ਰ-ਸਪੇਸ 'ਤੇ ਵਾਪਸ ਨਹੀਂ ਆਉਂਦੇ, ਅਤੇ kTLS ਵਿੱਚ ਨਵੇਂ ਕੀਜ਼ ਲਾਗੂ ਕਰਨ ਦਾ ਇੰਟਰਫੇਸ ਨਹੀਂ ਹੈ, ਇਸ ਕਰਕੇ ਓਫਲੋਡ ਤੋਂ ਬਾਅਦ ਕਨੈਕਸ਼ਨ `KeyUpdate` ਨਾਲ ਸਹਿਮਤ ਨਹੀਂ ਹੁੰਦਾ, ਅਤੇ ਕ੍ਰਿਪਟੋ ਸੂਟ ਦੇ ਗੁਪਤਤਾ ਯੋਗਜਾਤਾ ਲਾਗ ਨੂੰ ਟ੍ਰੈਕ ਨਹੀਂ ਕਰਦਾ; ਲੰਮੇ-ਸਮੇਂ ਦੇ ਕਨੈਕਸ਼ਨਾਂ ਨੂੰ ਲਾਗ ਤੋਂ ਪਹਿਲਾਂ ਆਪਣੇ-ਆਂ ਪੁਨਰ-ਰਚਨਾ ਕਰਨੀ ਚਾਹੀਦੀ ਹੈ, ਜਾਂ ਯੂਜ਼ਰ-ਸਪੇਸ TLS ਵਿੱਚ ਰੱਖਣਾ ਚਾਹੀਦਾ ਹੈ।

## ਫਾਈਲ ਲੇਆਉਟ

- `src/stream/`: `TlsConnector`, `TlsAcceptor`, `TlsStream`, `TlsReadHalf`, `TlsWriteHalf`, `TlsIo`, `SecretExtract` ਅਤੇ `KtlsState`। ਜ਼ਿੰਮੇਵਾਰੀ ਅਨੁਸਾਰ ਵੰਡ: `connector.rs` (ਕਲਾਈਂਟ ਅਤੇ ਸਰਵਰ ਐਂਟਰੀ), `state.rs` (ਸਟੇਟ ਮਸ਼ੀਨ ਅਤੇ ਰਿਕਾਰਡ ਵਿੰਡੋ), `record/` (ਰਿਕਾਰਡ ਇਨਕ੍ਰਿਪਸ਼ਨ/ਡੀਕ੍ਰਿਪਸ਼ਨ: `mod.rs` ਡਿਸਪੈਚ, `decrypt.rs` ਡੀਕ੍ਰਿਪਟ, `encrypt.rs` ਇਨਕ੍ਰਿਪਟ), `drive.rs` (ਟ੍ਰਾਂਸਫਰ ਡ੍ਰਾਈਵਰ), `rw.rs` (ਰਿਡ/ਰਾਈਟ ਟ੍ਰਾਂਸਫਰ), `handshake.rs` (ਹੇਂਡਸ਼ੇਕ, ਰੀਫ੍ਰੈਸ਼ ਅਤੇ ਕਲੋਜ਼), `split.rs` (`TlsSplit` ਅਤੇ ਰਿਡ/ਰਾਈਟ ਅੱਧ), `sni.rs` (ਇੰਕਰੀਮੈਂਟਲ ClientHello SNI ਸਨੂਪਿੰਗ ਅਤੇ ਸਲਾਈਸ ਪਾਰਸਰ), `ktls.rs` (ਕੀਰਨੈੱਲ ਓਫਲੋਡ), `idle.rs` (`TlsState` ਅਤੇ ਡੀਸੈਂਬਲ ਐਂਟਰੀ)।
- `src/ktls.rs`: ਟ੍ਰੈਫਿਕ ਕੀਜ਼ ਤੋਂ `KtlsKey` 'ਚ ਸ਼ੁੱਧ Rust ਟਰਾਂਸਫਰਮੇਸ਼ਨ; ਓਫਲੋਡ ਡਿਟੈਕਸ਼ਨ ਅਤੇ ਸਾਕੇਟ ਇੰਸਟੋਲੇਸ਼ਨ `AsKtlsFd` ਟ੍ਰਾਂਸਫਰ ਕਨੈਕਟ 'ਚ ਸ਼ਾਮਲ ਹਨ, ਇਹ crate ਪਲੈਟਫਾਰਮ ਪੈਕੇਜ ਦਾ ਨਾਮ ਨਹੀਂ ਲੈਂਦਾ।
- `src/error.rs`: `TlsError` ਅਤੇ `io::Error` ਤੱਕ ਮੈਪਿੰਗ; `Io` ਵੇਰੀਐਂਟ `hio_trait::IoError` ਨੂੰ ਵੀਜੇ ਤੌਰ 'ਤੇ ਸੰਭਾਲਦਾ ਹੈ।
- `examples/tls_echo.rs`: ਹੇਂਡਸ਼ੇਕ, ਈਕੋ ਅਤੇ ਕਲੋਜ਼ ਦਾ ਪੂਰਾ ਡੈਮੋ; `examples/sni_resolver.rs` SNI ਰੈਸੋਲਵਰ ਕਾਲਬੈਕ ਤੋਂ ਕਨਫਿਗ ਧਾਰਨ ਕਰਕੇ ਹੇਂਡਸ਼ੇਕ ਦਾ ਡੈਮੋ।

## ਵਰਤੋਂ ਅਤੇ ਇੰਟਰਫੇਸ

ਕਲਾਈਂਟ `TlsConnector::connect` ਵਰਤਦਾ ਹੈ, ਸਰਵਰ `TlsAcceptor::accept` ਵਰਤਦਾ ਹੈ। ਦੋਵੇਂ ਕਿਸੇ ਵੀ `TlsIo` ਇੰਪਲੀਮੈਂਟ ਕਰਨ ਵਾਲੀ ਸਟ੍ਰੀਮ ਲੈਂਦੇ ਹਨ, ਦੋਵੇਂ ਕਲੋਨ ਹੋ ਸਕਦੇ ਹਨ; ਕੰਸਟ੍ਰਕਟ 'ਤੇ ਦਿੱਤਾ `Rc<BufPool>` ਹਰ ਸਟ੍ਰੀਮ ਲਈ ਵਿੰਡੋ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਕੋਰ ਬੱਫਰਾਂ ਨਾਲ ਸਾਂਝੀ 1 Hz ਰੀਕਲਿੰਗ।

`TlsIo` ਨਾਰਮਲ ਬਿਲਡ ਵਿੱਚ `AsyncReadRentVec + AsyncWriteRentVec` ਦੇ ਬਰਾਬਰ ਹੈ; Linux 'ਤੇ ਅਤੇ `ktls` ਚਾਲੂ ਹੋਣ 'ਤੇ `AsKtlsFd` ਵੀ ਲਾਜ਼ਮੀ ਹੈ। `TlsStream::get_ref` ਬੇਸ ਟ੍ਰਾਂਸਫਰ ਨੂੰ ਬੋਰੋ ਕਰਦੀ ਹੈ।

ਜਦੋਂ ਸਰਟੀਫਿਕੇਟ SNI ਦੇ ਨਾਲ ਬਦਲਦਾ ਹੈ, ਤਾਂ `TlsAcceptor::accept_with_resolver` ਵਰਤੋਂ ਕਰੋ। ਇਹ ਪਹਿਲੇ ClientHello ਨੂੰ ਪੂਲ ਕੀਤੇ ਬਲਾਕ ਵਿੱਚ ਪੜ੍ਹਦਾ ਹੈ, ਕਲਾਇੰਟ ਵੱਲੋਂ ਦਿੱਤੇ ਹੋਸਟਨਾਮ ਦੇ ਆਧਾਰ 'ਤੇ ਰੈਜ਼ੋਲਿਊਸ਼ਨ ਕਾਲਬੈਕ ਦੀ ਉਡੀਕ ਕਰਦਾ ਹੈ, ਫਿਰ ਉਹੀ ਬਲਾਕ ਹੈਂਡਸ਼ੇਕ ਨੂੰ ਸੌਂਪਦਾ ਹੈ, ਇਸ ਲਈ ਐਨਕ੍ਰਿਪਟੇਡ ਡਾਟਾ ਦੁਬਾਰਾ ਨਹੀਂ ਪੜ੍ਹਿਆ ਜਾਂਦਾ। ਜਦੋਂ ਕਾਲਬੈਕ `None` ਵਾਪਸ ਕਰੇ, ਤਾਂ ਕਨੈਕਸ਼ਨ ਨੂੰ `TlsError::NoCertificate` ਨਾਲ ਸਮਾਪਤ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

ਹੇਠਲਾ ਉਦਾਹਰਨ `examples/sni_resolver.rs` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ:

```rust
//! ਇੱਕ ਨਕਲੀ TLS ਕਨੈਕਸ਼ਨ ਦੇ SNI ਤੋਂ ਸਰਵਰ ਕੌਨਫਿਗਰੇਸ਼ਨ ਪਾਰਸ ਕਰੋ।
//!
//! ਸਰਟੀਫਿਕੇਟ ਪ੍ਰੋਸੈਸ ਦੇ ਅੰਦਰ ਜਨਰੇਟ ਹੁੰਦਾ ਹੈ, ਰੈਜ਼ੋਲਿਊਸ਼ਨ ਕਾਲਬੈਕ ਕਲਾਇੰਟ ਵੱਲੋਂ ਦਿੱਤਾ ਹੋਸਟਨਾਮ ਵੇਖ ਸਕਦਾ ਹੈ, ਸਰਵਰ ਇੱਕ ਪੇਲੋਡ ਪੜ੍ਹਨ ਤੋਂ ਬਾਅਦ
//! ਕਨੈਕਸ਼ਨ ਬੰਦ ਕਰ ਦਿੰਦਾ ਹੈ। ਪੂਰੀ ਪ੍ਰਕਿਰਿਆ ਨਿਰਧਾਰਤਕ ਮੈਮੋਰੀ ਬੈਕਐਂਡ 'ਤੇ ਚੱਲਦੀ ਹੈ।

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

/// ਸਵੈ-ਸਾਈਨ ਕੀਤੇ ਸਰਟੀਫਿਕੇਟ ਵਿੱਚ ਸ਼ਾਮਲ ਸਰਵਰ ਨਾਮ।
const SERVER_NAME: &str = "tenant.example.com";

/// ਕਲਾਇੰਟ ਵੱਲੋਂ ਭੇਜੇ ਗਏ ਬਾਈਟ।
const PAYLOAD: &[u8] = b"ping";

/// ਇੱਕੋ ਸਵੈ-ਸਾਈਨ ਕੀਤੇ ਸਰਟੀਫਿਕੇਟ ਲਈ ਕਲਾਇੰਟ ਅਤੇ ਸਰਵਰ ਕੌਨਫਿਗਰੇਸ਼ਨ ਤਿਆਰ ਕਰੋ।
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

`parse_client_hello_sni` ਉਹੀ ਸਲਾਈਸ ਪਾਰਸਰ ਉਪਲਬਧ ਕਰਵਾਉਂਦਾ ਹੈ, ਜਿਸਨੂੰ QUIC ਦਾ `CRYPTO` ਸਟ੍ਰੀਮ ਮੁੜ ਵਰਤ ਸਕਦਾ ਹੈ: ClientHello ਦੇ ਹੈਂਡਸ਼ੇਕ ਬਾਡੀ ਨੂੰ—ਇੱਕ ਬਾਈਟ ਦਾ ਟਾਈਪ ਅਤੇ ਤਿੰਨ ਬਾਈਟ ਦੀ ਲੰਬਾਈ ਨੂੰ ਛੱਡ ਕੇ—ਪਾਸ ਕਰਨ 'ਤੇ ਇਹ ਪਹਿਲਾ DNS ਨਾਮ ਪੜ੍ਹਦਾ ਹੈ।

ਕੈਸ਼ਿੰਗ ਨੀਤੀ ਦੀ ਜ਼ਿੰਮੇਵਾਰੀ ਕਾਲਰ ਕੋਲ ਹੁੰਦੀ ਹੈ; [hio_cert](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md) ਇਸ ਹੁਕ ਦੇ ਉੱਪਰ ਇੱਕ-ਕੋਰ ਸਰਟੀਫਿਕੇਟ ਕੈਸ਼ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

ਕਰਨਲ ਅਫਲੋਡ ਚਾਲੂ ਕਰਨ ਲਈ, ਪਹਿਲਾਂ ਕੁੰਜੀ ਖਿੱਚਣ ਖੋਲ੍ਹੋ, ਫਿਰ Linux ਬਿਲਡ ਵਿੱਚ `ktls` ਫੀਚਰ ਚਾਲੂ ਕਰੋ:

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

## ਕਰਨਲ ਅਨਲੋਡ ਸਥਿਤੀ

`TlsStream::ktls_state()` ਦੱਸਦਾ ਹੈ ਕਿ ਇਹ ਕਨੈਕਸ਼ਨ ਕਿਹੜੇ ਪੜਾਅ ਤੱਕ ਪਹੁੰਚਿਆ ਹੈ, ਅਤੇ `is_ktls_offloaded()` ਦਾ ਅਰਥ `ktls_state() == KtlsState::Offloaded` ਹੈ:

- `Unsupported`: ਇਹ ਅਜੇ ਵੀ ਯੂਜ਼ਰ-ਸਪੇਸ TLS ਹੈ—ਬਿਲਡ ਵਿੱਚ `ktls` ਨਹੀਂ ਹੈ, ਟ੍ਰਾਂਸਪੋਰਟ ਨੂੰ ਨੰਗਾ ਡਿਸਕ੍ਰਿਪਟਰ ਨਹੀਂ ਮਿਲਿਆ, ਕਰਨਲ ਵਿੱਚ `tls` ਮੋਡਿਊਲ ਨਹੀਂ ਹੈ, ਜਾਂ ਯੂਜ਼ਰ-ਸਪੇਸ ਸਟੇਟ ਮਸ਼ੀਨ 'ਤੇ ਅਜੇ ਵੀ ਅਨਪਲਾਈ ਕੀਤੇ ਨਾ ਗਏ ਰਿਕਾਰਡ ਹਨ;
- `CipherUnsupported`: ਸਹਿਮਤ ਹੋਇਆ ਸਾਈਫ਼ਰ ਸੂਟ ਕਰਨਲ ਵਿੱਚ ਰਿਕਾਰਡ ਫਾਰਮੈਟ ਨਹੀਂ ਰੱਖਦਾ; ਕਰਨਲ ਹੋਰ ਸਾਈਫ਼ਰ ਸੂਟਾਂ ਨੂੰ ਅਨਲੋਡ ਕਰ ਸਕੇ, ਤਾਂ ਵੀ ਇਹ ਯੂਜ਼ਰ-ਸਪੇਸ 'ਤੇ ਹੀ ਰਹਿੰਦਾ ਹੈ;
- `Offloaded`: ਕਰਨਲ ਨੇ ਰਿਕਾਰਡ ਸੁਰੱਖਿਆ ਸੰਭਾਲ ਲਈ ਹੈ ਅਤੇ ਯੂਜ਼ਰ-ਸਪੇਸ ਸਟੇਟ ਮਸ਼ੀਨ ਨੂੰ ਛੱਡ ਦਿੱਤਾ ਗਿਆ ਹੈ;
- `Failed`: ਕੀ-ਟ੍ਰਾਂਸਫਰ ਨੇ ਯੂਜ਼ਰ-ਸਪੇਸ ਸਟੇਟ ਮਸ਼ੀਨ ਨੂੰ ਲੈ ਲਿਆ ਸੀ, ਪਰ ਇੰਸਟਾਲੇਸ਼ਨ ਅਸਫਲ ਰਹੀ; ਇਸ ਤੋਂ ਬਾਅਦ ਕਨੈਕਸ਼ਨ `ConnectionAborted` ਐਰਰ ਦਿੰਦਾ ਹੈ।

`hio_trait::Cap::ktls` "ਕੰਪਾਈਲ-ਟਾਈਮ ਅਤੇ ਡਿਟੈਕਸ਼ਨ-ਟਾਈਮ ਉਪਲਬਧਤਾ" ਦਰਸਾਉਂਦਾ ਹੈ, ਜਦਕਿ `KtlsState` "ਇਸ ਸਟ੍ਰੀਮ ਦੇ ਵਾਸਤਵਿਕ ਪੜਾਅ" ਦਰਸਾਉਂਦਾ ਹੈ; ਦੋਵਾਂ ਨੂੰ ਮਿਲਾ ਕੇ ਵਰਤੋਂ ਨਾ ਕਰੋ। `USER_TLS_SIZE` ਇੱਕ ਯੂਜ਼ਰ-ਸਪੇਸ ਕਨੈਕਸ਼ਨ ਸਟੇਟ ਮਸ਼ੀਨ ਦੀ ਅਧਿਕਤਮ ਬਾਈਟ ਸੀਮਾ ਹੈ, `user_tls_size` ਉਸ ਸਟ੍ਰੀਮ ਦੀ ਮੌਜੂਦਾ ਵਰਤੋਂ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਜੋ ਅਨਲੋਡ ਹੋਣ ਤੋਂ ਬਾਅਦ 0 ਹੁੰਦੀ ਹੈ।

`ktls_version`, `ktls_cipher`, `ktls_key_of_secret` ਅਤੇ `ktls_key_of_raw` rustls ਵਰਜ਼ਨ, ਸਾਈਫ਼ਰ ਸੂਟ ਅਤੇ ਟ੍ਰੈਫਿਕ ਕੀਜ਼ ਨੂੰ kTLS ਨਿਰੂਪਣ ਵਿੱਚ ਬਦਲਣ ਦੀ ਸਹੂਲਤ ਦਿੰਦੇ ਹਨ; ਇਹ ਸਿਰਫ਼ ਡ੍ਰਾਈਵਰ-ਸਾਈਡ ਇੰਸਟਾਲੇਸ਼ਨ ਪੈਰਾਮੀਟਰ ਤਿਆਰ ਕਰਦੇ ਸਮੇਂ ਵਰਤੇ ਜਾਂਦੇ ਹਨ।

rustls ਕਾਨਫਿਗ ਵਿੱਚ `alpn_protocols` ਸੈੱਤ ਕਰਨ 'ਤੇ, ਹੈਂਡਸ਼ੇਕ ਬਾਅਦ ਗੱਲਬਾਤ ਨਤੀਜਾ ਪੁੱਛਿਆ ਜਾ ਸਕਦਾ ਹੈ:

```rust
let proto = tls.alpn_protocol();
```

## ਪੜ੍ਹ/ਲਿਖ ਸਪਲਿਟ

ਹੈਂਡਸ਼ੇਕ ਬਾਅਦ `TlsStream` ਨੂੰ ਦੋ ਅੱਧਿਆਂ ਵਿੱਚ ਵੰਡਿਆ ਜਾ ਸਕਦਾ ਹੈ, ਤਾਂ ਜੋ ਪੜ੍ਹਨ ਅਤੇ ਲਿਖਣ ਆਪਣੇ-ਆਪ ਚੱਲ ਸਕਣ:

```rust
use hio_tcp::TcpStream;

let (rd, wr) = tls.into_split_with(TcpStream::into_split);
```

`into_split_with` ਸਿਰਫ਼ ਇੱਕ `FnOnce(S) -> (R, W)` ਲੈਂਦਾ ਹੈ, ਇਸ ਲਈ TLS ਪਰਤ ਕਿਸੇ ਖਾਸ ਸਾਕੇਟ ਤਰ੍ਹਾ 'ਤੇ ਨਿਰਭਰ ਨਹੀਂ ਹੈ, ਜੋ ਵੀ ਕਲੋਜ਼ਰ ਟਰਾਂਸਪੋਰਟ ਨੂੰ ਵੰਡ ਸਕੇ ਚੱਲੇਗਾ।

ਦੋਵੇਂ ਅੱਧੇ TLS ਸਥਿਤੀ ਅਤੇ ਦੋਵਾਂ ਦਿਸ਼ਾਵਾਂ ਦੇ ਇੱਕ-ਥ੍ਰੈਡ ਲਾਕ ਸਾਂਝੇ ਕਰਦੇ ਹਨ: ਸਿਫ਼ਰ ਪਾਠਨਾ ਸਿਰਫ਼ ਪੜ੍ਹਨ ਵਾਲਾ ਗੇਟ ਆਕ੍ਰਿਤ ਕਰਦਾ ਹੈ, ਰਿਕਾਰਡ ਭੇਜਣਾ ਸਿਰਫ਼ ਲਿਖਣ ਵਾਲਾ ਗੇਟ, ਜਦੋਂ ਇੱਕ ਪਾਰਸ਼ ਨੈੱਟਵਰਕ ਦੀ ਉਡਾਣ ਲੈ ਰਿਹਾ ਹੈ ਤਾਂ ਦੂਜਾ ਪਾਰਸ਼ ਫਿਰ ਵੀ ਭੇਜ ਸਕਦਾ ਹੈ। ਹਰੇਕ ਅੱਧੇ 'ਤੇ `is_ktls_offloaded`, `user_tls_size` ਅਤੇ `alpn_protocol` ਮੌਜੂਦ ਹੈ। ਸਪਲਿਟ ਬਾਅਦ ALPN ਇੱਕ ਬਾਈਟ ਕੈਸ਼ ਵੱਲੋਂ ਜਵਾਬ ਦਿੰਦਾ ਹੈ, `h2` ਅਤੇ `http/1.1` ਤੋਂ ਇਲਾਵਾ ਪ੍ਰੋਟੋਕੋਲ ਸਿਰਫ਼ ਸਪਲਿਟ ਤੋਂ ਪਹਿਲਾਂ `TlsStream` ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ।

ਹੇਠਲਾ ਪੂਰਾ ਚੱਲ ਸਕਣ ਵਾਲਾ ਉਦਾਹਰਨ `examples/tls_echo.rs` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ:

```rust
//! TLS ਲਿਸਨਰ ਅਤੇ TLS ਕਲਾਇੰਟ ਰਾਹੀਂ ਇੱਕ ਪੇਲੋਡ ਈਕੋ ਕਰੋ।
//!
//! ਪ੍ਰੋਗਰਾਮ ਨਿਰਧਾਰਤਕ ਮੈਮੋਰੀ ਬੈਕਐਂਡ 'ਤੇ ਚੱਲਦਾ ਹੈ: ਸਰਟੀਫਿਕੇਟ ਪ੍ਰੋਸੈਸ ਦੇ ਅੰਦਰ ਜਨਰੇਟ ਹੁੰਦਾ ਹੈ ਅਤੇ ਦੋਵਾਂ ਪਾਸਿਆਂ ਦੇ ਹੈਂਡਸ਼ੇਕ ਇੱਕੋ-ਕੋਰ ਐਕਜ਼ੀਕਿਊਟਰ ਦੁਆਰਾ
//! ਪੋਲਿੰਗ ਰਾਹੀਂ ਅੱਗੇ ਵਧਾਏ ਜਾਂਦੇ ਹਨ, ਇਸ ਲਈ ਪ੍ਰਿੰਟ ਹੋਈ ਪੇਲੋਡ ਲੰਬਾਈ ਹਰ ਪਲੇਟਫਾਰਮ 'ਤੇ ਇੱਕੋ ਜਿਹੀ ਰਹਿੰਦੀ ਹੈ।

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

/// ਸਵੈ-ਸਾਈਨ ਕੀਤੇ ਸਰਟੀਫਿਕੇਟ ਵਿੱਚ ਸ਼ਾਮਲ ਸਰਵਰ ਨਾਮ।
const SERVER_NAME: &str = "localhost";

/// ਕਲਾਇੰਟ ਵੱਲੋਂ ਭੇਜੇ ਜਾਣ ਅਤੇ ਵਾਪਸ ਮਿਲਣ ਦੀ ਉਮੀਦ ਕੀਤੇ ਬਾਈਟਾਂ ਦੀ ਗਿਣਤੀ।
const PAYLOAD_LEN: usize = 64 * 1024;

/// ਇੱਕੋ ਸਵੈ-ਸਾਈਨ ਕੀਤੇ ਸਰਟੀਫਿਕੇਟ ਲਈ ਕਲਾਇੰਟ ਅਤੇ ਸਰਵਰ ਕੌਨਫਿਗਰੇਸ਼ਨ ਤਿਆਰ ਕਰੋ।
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
    // ਸਰਵਰ ਇੱਕ ਕਨੈਕਸ਼ਨ ਸਵੀਕਾਰਦਾ ਹੈ, ਇੱਕ ਪੇਲੋਡ ਪੜ੍ਹਦਾ ਹੈ ਅਤੇ ਉਸਨੂੰ ਬਿਨਾਂ ਬਦਲਾਅ ਈਕੋ ਕਰਦਾ ਹੈ।
    let server = spawn_local(async move {
      let (stream, _peer) = listener.accept().await?;
      let mut tls = acceptor.accept(stream).await?;
      let (res, payload) = tls.read_exact(vec![0u8; PAYLOAD_LEN]).await;
      res?;
      let (res, _echoed) = tls.write_all(payload).await;
      res?;
      // ਕਲਾਇੰਟ ਪਹਿਲਾਂ ਬੰਦ ਹੁੰਦਾ ਹੈ; ਉਸ ਤੋਂ ਪਹਿਲਾਂ ਈਕੋ ਕੀਤਾ ਡਾਟਾ ਅਜੇ ਵੀ ਪੜ੍ਹਨਯੋਗ ਰਹਿੰਦਾ ਹੈ।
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

    // ਕਲਾਇੰਟ ਦਾ ਕਲੋਜ਼ ਨੋਟਿਸ ਸਰਵਰ ਦੀ ਪੜ੍ਹਾਈ ਸਮਾਪਤ ਕਰਦਾ ਹੈ, ਸਰਵਰ ਟ੍ਰਾਂਸਪੋਰਟ ਕਲੋਜ਼ ਤੋਂ ਪਹਿਲਾਂ
    // ਆਪਣਾ ਕਲੋਜ਼ ਨੋਟਿਸ ਭੇਜਦਾ ਹੈ।
    tls.shutdown().await?;
    let echoed = server.await??;
    assert_eq!(echoed, PAYLOAD_LEN);
    Ok::<(), IoError>(())
  })?;
  Ok(())
}
```

## ਪ੍ਰਦਰਸ਼ਨ ਮੁਲਾਂਕਣ ਵੇਰਵਾ

${ ./bench/detail.md }
