[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![अंग्रेजी](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/README.md) [![सरलीकृत चिनियाँ](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/anydb/hio-tls/blob/main/cert/i18n/zh/README.md)

# hio_cert

hio को एकल-कोर गतिशील प्रमाणपत्र क्यास।

TLS लिसनर वा QUIC एन्डपोइन्टले होस्टनामअनुसार क्यासबाट सर्भर कन्फिगरेसन माग्छन्। नयाँ होस्टनामले एकपटक मात्र लोडिङ ट्रिगर गर्छ, र लोडिङ [hio_cert_trait](https://atomgit.com/anydb/hio-tls/blob/main/cert_trait/i18n/zh/README.md) को `CertLoader` मार्फत पूरा हुन्छ; एउटै होस्टनामका समकालिक अनुरोधहरूले यही लोडिङ साझा गर्छन्, र वाइल्डकार्ड प्रमाणपत्रले आफ्ना सबै एक-स्तरीय सबडोमेनलाई एउटै प्रतिलिपिले ओभरराइट गर्छ।

क्याशले क्रस-कोर प्रिमिटिभ समात्दैन: अवस्था `Rc`, `RefCell` र `Cell` मा राखिन्छ। rustls कन्स्ट्रक्टरले मागेको साझा कन्फिगरेसन मात्र `Arc` प्रयोग गर्छ।

## मुख्य विशेषताहरू

- आवश्यकताअनुसार SNI लोडिङ: `hio_cert_trait` को असिंक `CertLoader` अनुबन्धमार्फत लोड गरिन्छ। प्रमाणपत्र एकपटक मात्र विश्लेषण गरिन्छ, निजी किंख graviola प्रदायकले लीफ प्रमाणपत्रसँग मिलाउँछ, र प्रत्येक प्रविष्टिले TCP र QUIC दुवैको सर्भर कन्फिगरेसन राख्छ।
- समकालिक ब्रेकथ्रु सुरक्षा: एउटै होस्टनामका समकालिक मिसहरूमा केवल एउटा लोडिङ मात्र निष्पादन गरिन्छ। प्रत्येक होस्टका लागि एउटा `Notify` ले सबै प्रतीक्षारतहरूलाई जगाउँछ, बाटोमा रहेका लोडिङ सूचीको सीमा हुन्छ, स्लट खाली हुँदा पङ्क्तिमा प्रतीक्षा गरिरहेका सबै अनुरोधहरू जगाइन्छन्, र प्रत्येक लोडिङको समयसीमा हुन्छ।
- स्वतन्त्र ऋणात्मक क्याश: प्रमाणपत्र नभएको र "लोड हुँदा नै समाप्त" भएका एक मिनेटका लागि क्याश गरिन्छ; लोडरका क्षणिक त्रुटिले अझ छोटो रिट्राइल प्रयोग गर्छ र `remove` कहिल्यै कल गर्दैन।
- डिफाल्ट S3-FIFO निकासन: नयाँ प्रविष्टि सानो कतारमा जान्छ, पुनर्प्रयोग भएका प्रविष्टिहरू मुख्य कतारमा बढुवा हुन्छन्, र शुद्ध स्क्यानले मुख्य कतारलाई प्रदूषित गर्दैन; LRU पनि छनोट गर्न सकिन्छ, `max_cert_cnt` ले होस्ट प्रविष्टिको सङ्ख्या सीमित गर्छ।
- समाप्तिको दुई मार्ग छन्: `not_after` पार भइसकेको प्रविष्टि मिल्दा त्यसलाई हटाइन्छ, लोडरलाई सूचित गरिन्छ र एकपटक पुनर्लोड गरिन्छ; पुनर्लोडपनि समाप्त प्रमाणपत्र भए फेरि सूचित गरी ऋणात्मक क्याशमा लेखिन्छ। प्रत्येक कोरमा एउटा स्क्यान कोरुटिनले एक दिनभित्र समाप्त हुने प्रविष्टि हटाउने, पहिले नै समाप्त भएका प्रमाणपत्र सूचित गर्ने, र निष्क्रिय प्रविष्टि र ऋणात्मक क्याश सफा गर्ने काम गर्छ।
- जेनेरिक डोमेन प्रमाणपत्रले सबै एक-स्तरीय उपडोमेनलाई समेट्छ, टप-लेभल डोमेन छुट्टै विश्लेषण गरिन्छ; डिफाल्ट स्कोपको प्रमाणपत्रले SNI नपठाएका क्लाइन्ट समेटेर कुनै पनि होस्टलाई जवाफ दिन्छ।
- `resolve_tcp` र `resolve_quic` ले एउटै एन्ट्री साझा गर्छन्, तर प्रत्येकले आफ्नो ALPN सूचीसहितको कन्फिगरेसन फर्काउँछ; अन्य कोरहरूले नवीकरण गरिएका प्रमाणपत्र जारी गर्नुअघि `invalidate` प्रयोग गरी त्यो होस्ट, त्यसको नकारात्मक उत्तर र साझा डिफल्ट एन्ट्रीलाई हटाउन सकिन्छ। डिफल्ट एन्ट्रीले सबै होस्टहरूलाई सेवा दिन्छ, त्यसैले यसमा निर्भर अन्य होस्टहरूले पनि अर्को पटक रिजोल्व गर्दा पुनःलोड गर्नेछन्।
- लीफ प्रमाणपत्रको वैधता अवधि शुद्ध Rust DER पाठकले विश्लेषण गर्छ, RFC 5280 को `UTCTime` र `GeneralizedTime` समर्थन गर्छ; लीफ प्रमाणपत्रको फिङ्गरप्रिन्टका लागि graviola को SHA-256 प्रयोग गरिन्छ।
- `ExecClock` मार्फत वर्तमान `hio` एक्जिक्युटरमा क्यास हुनुभएको स्थूल-स्तरीय वाल-क्लक सिधै पढ्नुहोस् (रनटाइम नभए सिस्टम क्लकमा फर्किनुहोस्), जसले ह्यान्डसेक र स्क्यान पथमा बारम्बार सिस्टम कल हुनबाट बचाउँछ।
- सार्वजनिक सब-मोड्युल `bundle` (`prepare`, `chain_der`, `key_der`, `server_config_builder`, `build_server_config`, `build_ktls_server_cfg`, `build_cfg`) र `client` (`ClientVerifyMode`, `client_config_builder`, `load_system_root_store`, `load_pem_root_store`, `NoVerify`, `VerifyChain`, `client_config`, `tls_connector`) तल्ला तहका घटकहरूले प्रमाणपत्र विश्लेषण, kTLS सर्भर कन्फिग र `SSL_CERT_FILE`/`SSL_CERT_DIR` क्लाइन्ट विश्वसनीयता जाँच पुनःप्रयोग गर्न सक्ने गरी खोलिने गरिएको छ।

## कन्फिगरेसन

`CertStoreCfg::new` को प्रारम्भिक नीति:

- डिफाल्ट रूपमा `EvictPolicy::S3Fifo` प्रयोग गरिन्छ।
- सटीक र जेनेरिक डोमेन प्रविष्टिहरूको सङ्ख्या सीमा छ, डिफाल्ट रूपमा निष्क्रियता-आयु सक्रिय हुँदैन।
- चलिरहेका लोडिङहरूको सङ्ख्या सीमा छ, एउटा लोडिङमा समयसीमा छ।
- नकारात्मक उत्तरको आयु छ, क्षणिक विफलताले अझ छोटो आयु प्रयोग गर्छ, र दुवैको सङ्ख्या छुट्टाछुट्टै सीमित छ।
- स्क्यानले समाप्तिको कति समयअघि प्रविष्टि हटाउँछ र पृष्ठभूमि स्क्यानको अन्तराल कति हुन्छ।
- TCP र QUIC को ALPN सूची डिफाल्ट रूपमा ख

## प्रयोग

निम्न उदाहरण `examples/static_cert.rs` सँग मेल खान्छ।

```rust
//! क्यासमार्फत TCP र QUIC दुवैलाई एउटै क्लेम प्रमाणपत्र उपलब्ध गराइन्छ।
//!
//! डिफल्ट दायरा नामित होस्ट र SNI नपठाएका क्लाइन्ट दुवैलाई जवाफ दिन्छ,
//! क्यासले एकपटक लोड गरी आ-आफ्नै ALPN सूची भएका TCP र QUIC सर्भर कन्फिगरेसन तयार गर्छ।

#![expect(
  clippy::disallowed_macros,
  reason = "the example prints its result to stdout"
)]

use std::error::Error;

use hio::rt::Runtime;
use hio_cert::{CertStore, CertStoreCfg, StaticCert, SystemClock};
use hio_cert_trait::{CertBundle, CertScope};

fn main() -> Result<(), Box<dyn Error>> {
  let bundle = CertBundle::der(
    vec![hio_fixture::LOCALHOST_CERT_DER.to_vec().into_boxed_slice()],
    hio_fixture::KEY_DER.to_vec().into_boxed_slice(),
  )
  .with_scope(CertScope::Default);
  let store = CertStore::new(
    StaticCert::new(bundle),
    SystemClock,
    CertStoreCfg::new()
      .with_alpn_tcp(vec![b"h2".to_vec(), b"http/1.1".to_vec()])
      .with_alpn_quic(vec![b"h3".to_vec()]),
  );

  Runtime::new()?.block_on(async {
    let tcp = store
      .resolve_tcp(Some("localhost"))
      .await
      .expect("tcp configuration");
    let quic = store.resolve_quic(None).await.expect("quic configuration");
    println!(
      "tcp ALPN {:?}, quic ALPN {:?}",
      tcp.alpn_protocols, quic.alpn_protocols
    );
  });
  Ok(())
}
```
