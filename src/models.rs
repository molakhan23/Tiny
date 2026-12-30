use flate2::read::GzDecoder;
use sha1::{Digest, Sha1};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering}, time::Duration};

pub type Result<T> = std::result::Result<T, String>;
pub const ASR_REV: &str = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84";
pub const TT_REV: &str = "7a5531ca12c0712394664dd7dc9f94d888c9a6c5";
#[derive(Clone, Copy)]
pub struct Asset { pub repo: &'static str, pub name: &'static str, pub size: usize, sha: &'static str }
macro_rules! asset {($repo:literal,$name:literal,$size:literal,$sha:literal) => { Asset{repo:$repo,name:$name,size:$size,sha:$sha} }}
pub const ASSETS: &[Asset] = &[
    asset!("tinyasr","silero_vad.onnx.gz",1936861,"a7c248644718ed29544de783889463a292995045"),
    asset!("tinyasr","tinylid.bin.gz",3878012,"80dfd7679551ab9c2e8e4319e77810aeadea3dd8"),
    asset!("tinytranslate","core.ttpack.gz",25417297,"50403975f8e200331e5a5ee5c370956f3fa8d4ff"),
    asset!("tinytranslate","fa.ttpack.gz",3387800,"05258c8f8078f31419a20b33866bd6585c34110a"),
    asset!("tinytranslate","fa_out.ttpack.gz",7398815,"7b3e5294c7be9e76a493c5c8f0b32435b83f1eb6"),
    asset!("tinyasr","nl-sv-no-da-is-af.tzf.gz",38278216,"3899856af968762647f00c6d296a93497e87b93b"),
    asset!("tinytranslate","af.ttpack.gz",3378230,"ca1886cfa7a84372bb7c2631cfa8529e8d778c24"),
    asset!("tinytranslate","af_in.ttpack.gz",7003444,"e01eb9c5a91fa2e557e14a3aca12b2269ce879c4"),
    asset!("tinyasr","ro-sq.tzf.gz",36809390,"46092b338d97dc2892daa5025f33ea5ce5cccf6c"),
    asset!("tinytranslate","sq.ttpack.gz",3382852,"595090426372f45ee9a2ca71bbc6e96f7e61fbc2"),
    asset!("tinytranslate","sq_in.ttpack.gz",7005426,"6efa2a08d29bf82e3b0e2b0a41ddb7deb30018cc"),
    asset!("tinyasr","am.tzf.gz",36730123,"16a7dd25be899759c681947841406842d7687f32"),
    asset!("tinytranslate","am.ttpack.gz",3388488,"ad9abfae942c5a61b36ddc8cdedc3408b31922ef"),
    asset!("tinytranslate","am_in.ttpack.gz",7004920,"9d6235e36b1f1eec97446f6d28e0223ef85ab8e0"),
    asset!("tinyasr","ar.tzf.gz",31288207,"e5b5af55e1ffcb6a8810ac80c3f84070c519e02d"),
    asset!("tinytranslate","ar.ttpack.gz",3380796,"76c0ef08ebc974227a55fa675d0ac3fec9ab878e"),
    asset!("tinytranslate","ar_in.ttpack.gz",7006533,"6815d4b0c0883412b7cc455689a504497ec231a8"),
    asset!("tinyasr","ka-hy.tzf.gz",36813389,"912d07579523bce90740b97f6c34507873ecd3dd"),
    asset!("tinytranslate","hy.ttpack.gz",3405815,"b132ed22cc8cf92e94746d8cad129c01b6f94e31"),
    asset!("tinytranslate","hy_in.ttpack.gz",6992563,"fbf48a91a0a7189d6328d8f8ddeb66f1c4560a6a"),
    asset!("tinyasr","gu-bn-pa-si-or-as.tzf.gz",38290793,"55dd275c1bdfaf5ed1d01f5681bac8d145a0c1f2"),
    asset!("tinytranslate","as.ttpack.gz",3391238,"d3a526c18b0a68cbb87d7db7f29b758cb5d5ce27"),
    asset!("tinytranslate","as_in.ttpack.gz",6992767,"17d9e7147e706501631a15f166d6345d9ab75ada"),
    asset!("tinyasr","tr-az.tzf.gz",31313514,"1aaa2c366bd33dc6d269f126d5704a2b4aecc2c7"),
    asset!("tinytranslate","az.ttpack.gz",3396273,"38bfea28242df24a85d88d75b502bc09c97c7c44"),
    asset!("tinytranslate","az_in.ttpack.gz",7009167,"d1f795440852310a537c75f53a08f6dfa3ca6821"),
    asset!("tinyasr","tt-ba.tzf.gz",37754690,"a1416247f9cfb009222f5ae4fe6ee2463b132fdb"),
    asset!("tinytranslate","ba.ttpack.gz",3404025,"ceeb6f759a27794e72fd119f7660454ef5bef47d"),
    asset!("tinytranslate","ba_in.ttpack.gz",6998651,"feb6d23ddd6c3a77e34ebb403e119c340dc2843f"),
    asset!("tinyasr","bn.tzf.gz",35834382,"ee34ebaeaf5d2688142e9a1fb9daab21744f19a0"),
    asset!("tinytranslate","bn.ttpack.gz",3404511,"7b8991c73217165a6b3af98a95d22c7e8eb5635f"),
    asset!("tinytranslate","bn_in.ttpack.gz",7002511,"3206931d9b478cec665f57568ef3bdf89e34b03b"),
    asset!("tinyasr","be.tzf.gz",36771925,"4511fad2161cfce94c09f848f9a7ce9930f0c2af"),
    asset!("tinytranslate","be.ttpack.gz",3406675,"59ebfa53a8eff24e4c1ad80dcd477cd3dd7a7886"),
    asset!("tinytranslate","be_in.ttpack.gz",7012569,"f54dd1480a5e323089105706de9d7a6085a028d2"),
    asset!("tinyasr","bg-sr-hr-bs-sl-mk.tzf.gz",36792926,"b9ac452fb4267758da0232cb4420d6fa2fa7e804"),
    asset!("tinytranslate","bs.ttpack.gz",3387367,"7640c4b5cbb0999de0b75572df31d53a95324705"),
    asset!("tinytranslate","bs_in.ttpack.gz",7009348,"ce33f7d0a68553b522914eaa6fd33db2a3a46ad6"),
    asset!("tinytranslate","bg.ttpack.gz",3399875,"67c6e367f00337ecf846704e8c51477be9c2e82a"),
    asset!("tinytranslate","bg_in.ttpack.gz",7016825,"5f11d4bf71377b40dd97fa160d625e2f831b7869"),
    asset!("tinyasr","my.tzf.gz",35838550,"43675ed1906ef782fd3e6638925d9512b7a50d9a"),
    asset!("tinytranslate","my.ttpack.gz",3334082,"77a962ca60919e26b6413b9c2d4b03c31b7fe366"),
    asset!("tinytranslate","my_in.ttpack.gz",7013414,"2b73a7b42685496041830d6fd963c2b7b1da997b"),
    asset!("tinyasr","yue.tzf.gz",39728127,"072482a3ba57013df0d1028769ff7af8dfa1e42d"),
    asset!("tinytranslate","yue.ttpack.gz",3371774,"2797e6b38eed5b5a0d88acb598699205c7614518"),
    asset!("tinytranslate","yue_in.ttpack.gz",6975699,"238a14d4fdfe8b0e23e01deb5daa1f4fe6571993"),
    asset!("tinyasr","zh.tzf.gz",37248441,"ba43ae0609a817720c61a403bf7f7dd3039740b4"),
    asset!("tinytranslate","zh.ttpack.gz",3374439,"38bcfa80f8bcbb900743f162d80c4e71c40ce1fb"),
    asset!("tinytranslate","zh_in.ttpack.gz",7000540,"3618a9ec93545b9ebc980b99b252759f66f0d821"),
    asset!("tinytranslate","hr.ttpack.gz",3382127,"3faf83ac87031d1691ec25bba380c9e8325a94cb"),
    asset!("tinytranslate","hr_in.ttpack.gz",7006960,"de294be4e552d7d45ff867c8ae6f0847d8c30af3"),
    asset!("tinyasr","pl-cs-sk.tzf.gz",31813790,"793fdfaa21522e330f0e2d62b8bd8154be4d40df"),
    asset!("tinytranslate","cs.ttpack.gz",3387294,"de216911a1daa2271bcfe8c2a36ed680a2b3274b"),
    asset!("tinytranslate","cs_in.ttpack.gz",7015393,"23429d99d45266294e3a42340453189c68bbbd71"),
    asset!("tinytranslate","da.ttpack.gz",3382438,"92baf02a7b443eb9fbfea4373068ff11b8bdd770"),
    asset!("tinytranslate","da_in.ttpack.gz",7010287,"b07fc34daa8a26afa8000b5177b6c9a5428fea4b"),
    asset!("tinytranslate","nl.ttpack.gz",3381864,"368a7f04eafa29fbf225485f72ab639b3508d523"),
    asset!("tinytranslate","nl_in.ttpack.gz",7014683,"dda9a082eca5471e57d299a20ea2237d3ed2c61a"),
    asset!("tinyasr","en-ru-uk.tzf.gz",33400935,"b3c9fc7d8f0270eaeae847dfb85d43e81450308f"),
    asset!("tinytranslate","en.ttpack.gz",3379341,"899a8b25308821325e2ce0fa9db2f433e4cb7f9a"),
    asset!("tinytranslate","en_in.ttpack.gz",7045355,"22354445ca6dab2309506a553849c8fef42ed957"),
    asset!("tinyasr","hu-fi-et.tzf.gz",37774766,"06470ed242f8447ce4fbd9ff5474ab6a1bc18161"),
    asset!("tinytranslate","et.ttpack.gz",3384703,"e3398f4a727363f8be26952766f9fdee17c80764"),
    asset!("tinytranslate","et_in.ttpack.gz",7004381,"5f24f09af429b1cf97209dab903e77c094fa90cd"),
    asset!("tinytranslate","fi.ttpack.gz",3385707,"d4a0793b9a2f035705cc72239795adafdef703b7"),
    asset!("tinytranslate","fi_in.ttpack.gz",7011030,"92fc7e7fc2cb89efdf52e575372031f117e439ff"),
    asset!("tinyasr","fr-de.tzf.gz",32274593,"12ade73014b8d33d2b7b12fa23b8e8fd5e9180e0"),
    asset!("tinytranslate","fr.ttpack.gz",3375121,"ee18ac12e536c851a8e7386ce50f07b48a45b409"),
    asset!("tinytranslate","fr_in.ttpack.gz",7010033,"b1705e9b8bc3257e1fd4ff845c2282e142947852"),
    asset!("tinytranslate","ka.ttpack.gz",3402812,"04fa759518ecebc4d8ff70910c4375001f8f9957"),
    asset!("tinytranslate","ka_in.ttpack.gz",6993384,"279cb1023d2185784fd80d7eb7f46de62fec6f09"),
    asset!("tinytranslate","de.ttpack.gz",3385888,"533a753a165f6112c5779dc76007e42ab1559fa4"),
    asset!("tinytranslate","de_in.ttpack.gz",7011897,"157e9f76d6d8078e2bb69eeff69ae2c188c81b76"),
    asset!("tinyasr","el.tzf.gz",35845004,"5818dac493899ecc51719473660717419e3ff072"),
    asset!("tinytranslate","el.ttpack.gz",3399769,"3130dab7aac6670c936d33f7f98a9ff096fe97d6"),
    asset!("tinytranslate","el_in.ttpack.gz",7019115,"8ee0cfb108f65fc632277b74f5cceee3852af024"),
    asset!("tinytranslate","gu.ttpack.gz",3392050,"59022d26ac6d9f31e86eeaa7fece6fcbb50482fb"),
    asset!("tinytranslate","gu_in.ttpack.gz",6988932,"aab42abceba96b73c0c1db4b0ab24ebb754153d3"),
    asset!("tinyasr","he.tzf.gz",37799563,"31950e1a4d12af7f8964f91aefaf7d0b8449eb45"),
    asset!("tinytranslate","he.ttpack.gz",3377565,"2c68f840060d22b2b81d6d94a37868f75be7ff83"),
    asset!("tinytranslate","he_in.ttpack.gz",7016354,"6005cdf6e63e88f2a68f50cdafd7911836455ff0"),
    asset!("tinyasr","hi-mr-ur.tzf.gz",31845599,"27176a4e7ca0cb5f1b4fe709a5c60c257c372aeb"),
    asset!("tinytranslate","hi.ttpack.gz",3403029,"9073a5249994cfc400659e9b0eb6a3f899ade1e6"),
    asset!("tinytranslate","hi_in.ttpack.gz",7006245,"2541c972f1cc234e158e52ba4f22a9915f1607b7"),
    asset!("tinytranslate","hu.ttpack.gz",3393430,"d6e9d39e031fd50d9c81f6e02c4a30e9355b9e97"),
    asset!("tinytranslate","hu_in.ttpack.gz",7015104,"676146a25fb76673a7f9ec99dcf72a6c2077b301"),
    asset!("tinytranslate","is.ttpack.gz",3386910,"b70b96c702a014b3dd2058733a009a18c9ea7e24"),
    asset!("tinytranslate","is_in.ttpack.gz",7007167,"5966f48d5ae4f44e7e8b90f9eb9e237013027b56"),
    asset!("tinyasr","id-ms.tzf.gz",31307751,"e62b09365ba24bfeb475a8704dd6c37104669bf6"),
    asset!("tinytranslate","id.ttpack.gz",3374128,"91074b67707d02082ef6588fd6e5c7f6b262ebba"),
    asset!("tinytranslate","id_in.ttpack.gz",7006154,"cc761bc1716a2a1a8e5e36091777f518a5c9cde3"),
    asset!("tinyasr","en-es-it-pt.tzf.gz",32201841,"fa7fd4dd5521159511303a93b307cef17dfbd7b7"),
    asset!("tinytranslate","it.ttpack.gz",3382260,"d58121768e8b08d88052f4735deb34bae5079762"),
    asset!("tinytranslate","it_in.ttpack.gz",7019381,"3372b40c2e5f43372dceda7828c966f0a9b16429"),
    asset!("tinyasr","ja.tzf.gz",38764152,"72c82e4d2acc91d8a00adabec8f50d2e7c1266e4"),
    asset!("tinytranslate","ja.ttpack.gz",3390188,"74e21d19adcbcc61f361f218a2c763ac42827216"),
    asset!("tinytranslate","ja_in.ttpack.gz",7017503,"3252a6f66086e28e3c95b67bf6da82365ae706a8"),
    asset!("tinyasr","ta-te-kn-ml.tzf.gz",38749394,"023013fca051f4992c716fc187a42eb3ffd15deb"),
    asset!("tinytranslate","kn.ttpack.gz",3396591,"9c5ca014685b18e232738623aa17fa97b2d636a6"),
    asset!("tinytranslate","kn_in.ttpack.gz",6993443,"0713f509c07d87520d8c743eb73819476264eb67"),
    asset!("tinyasr","kk-ky.tzf.gz",37766871,"2c7ee4f5d434a94861f4b47bc2fa406a59605ee1"),
    asset!("tinytranslate","kk.ttpack.gz",3404135,"26f11049389d90453f2517bf49f371ea5bca734d"),
    asset!("tinytranslate","kk_in.ttpack.gz",7006090,"34527bdc8de381ec5f96eac1d47205e6de81ff67"),
    asset!("tinyasr","en-km.tzf.gz",30127841,"d27d2c9df9ecf6fdb60a7a4f5a08e22a402c2264"),
    asset!("tinytranslate","km.ttpack.gz",3419899,"9d7ef69984b05e5d8229c54c3b2fe625ade609e6"),
    asset!("tinytranslate","km_in.ttpack.gz",7005980,"b4d736f849db26fdcec31e41b763fdaeebfff351"),
    asset!("tinyasr","ko.tzf.gz",37771646,"f9bdfb76ffc02fc10a2ae16b1b759f62f5679b08"),
    asset!("tinytranslate","ko.ttpack.gz",3385690,"46031e1d77c778ee652a2a9e930fed7a4253ee16"),
    asset!("tinytranslate","ko_in.ttpack.gz",6992363,"d62d9bf8d0a85afa4c7b4992cd5e7b4730c5b9ff"),
    asset!("tinyasr","ku.tzf.gz",36787172,"de6b8d4792a4e1aaaba0ccf8cc228ff0fa72f65a"),
    asset!("tinytranslate","ku.ttpack.gz",3394550,"ab1364f5d15619b190749531be6ee71302ae76ce"),
    asset!("tinytranslate","ku_in.ttpack.gz",6996873,"225c7407ce23bc50743031d481404f1e36842ca1"),
    asset!("tinytranslate","ky.ttpack.gz",3408270,"31a0c5136e067a8175fa8f0bceca56aec33404cb"),
    asset!("tinytranslate","ky_in.ttpack.gz",7010168,"dd19f16b26ce0411e5633055004915c0f3d63418"),
    asset!("tinyasr","th-lo.tzf.gz",36804890,"63c26a1290c918b402e7cb198f3a9e934bc73ff5"),
    asset!("tinytranslate","lo.ttpack.gz",3415249,"02924904c6adfdbfd5fd464846bf468ad4f35367"),
    asset!("tinytranslate","lo_in.ttpack.gz",6996360,"67cb154e0d2c52a3f92b15cd6ef981707ae3fb41"),
    asset!("tinyasr","lt-lv.tzf.gz",36807639,"86b59bf69fd4cba0d93dbf651f8c6f20320f57d8"),
    asset!("tinytranslate","lv.ttpack.gz",3386453,"35ad8123d2afe0e4189a2f0b4b2c64397c89c04e"),
    asset!("tinytranslate","lv_in.ttpack.gz",6991830,"dd0201fcfb096b4c8f41f4539bd1d5f75c7fd98f"),
    asset!("tinytranslate","lt.ttpack.gz",3385021,"bfcf4bcd31adf0483d4940d34a3eb974f0dcba34"),
    asset!("tinytranslate","lt_in.ttpack.gz",7009186,"da78ef8e84560fafabb34807f449748064cd8b91"),
    asset!("tinytranslate","mk.ttpack.gz",3401900,"9fc0e5723d3e4e915ad578e4397cf52677138b59"),
    asset!("tinytranslate","mk_in.ttpack.gz",7001455,"2614ca377e3b98612a24403116fceea5a0fca36f"),
    asset!("tinytranslate","ms.ttpack.gz",3374283,"4beafca0bc0b0e43df86022daf8b27dac35e0f0d"),
    asset!("tinytranslate","ms_in.ttpack.gz",7012281,"c96ee1874cb703f0353fb00a2f3521a7ce91242d"),
    asset!("tinytranslate","ml.ttpack.gz",3395453,"91474da878186c3f34af38a583d59fde15d0cf6a"),
    asset!("tinytranslate","ml_in.ttpack.gz",6999399,"c2adaabd0962e3527a461afcf12226d471ca1dd2"),
    asset!("tinytranslate","mr.ttpack.gz",3401585,"62100926dcb48146e2f9d863e4458fb93b760dee"),
    asset!("tinytranslate","mr_in.ttpack.gz",6991631,"d265a4a2b44159aaf72f19ee62c381c22a2eddc7"),
    asset!("tinyasr","mn.tzf.gz",36715471,"a41a44c3da359041fa0ba9e0a9220cd4bd11a799"),
    asset!("tinytranslate","mn.ttpack.gz",3391663,"525306042f319abd8bd54203c459f53d753a8111"),
    asset!("tinytranslate","mn_in.ttpack.gz",6980201,"1a2bd7c31890dd3035a86ea0310d70f63e68d43b"),
    asset!("tinytranslate","no.ttpack.gz",3380034,"bb461cf698c809d78aea7a348199ba747bbae9cc"),
    asset!("tinytranslate","no_in.ttpack.gz",7010545,"bee3ece4214d23ec02642f06208b1291d6b8d590"),
    asset!("tinytranslate","or.ttpack.gz",3410192,"a56734b25fdc5ee419836bafe8176d7952e09749"),
    asset!("tinytranslate","or_in.ttpack.gz",6990995,"b4acc96ecced658dcadacbdc8646504765f54817"),
    asset!("tinyasr","fa.tzf.gz",35815700,"548616f1c77cf1bc24e23b851b1d4f83310f2871"),
    asset!("tinytranslate","pl.ttpack.gz",3386460,"b5b8b7ae3ae9ac6514c9e324f9d0b7e7ac3a244d"),
    asset!("tinytranslate","pl_in.ttpack.gz",7015779,"10deb9535877bba7948855637efd62c0ba827e69"),
    asset!("tinytranslate","pt.ttpack.gz",3380506,"39d2164df164d390acaf2e4fac4b245d33a1f1b9"),
    asset!("tinytranslate","pt_in.ttpack.gz",7018898,"836ffc5fd4fbfb1cb35d4e606d6226fb8f4e55be"),
    asset!("tinytranslate","pa.ttpack.gz",3388779,"5a1d93137f4cc9df2e88629e6862a9fa3dedab68"),
    asset!("tinytranslate","pa_in.ttpack.gz",6986550,"1c15f6cd18d9dcc433c1ba7de28594a76d796e7f"),
    asset!("tinytranslate","ro.ttpack.gz",3383101,"d03e3906a0a0514dbc8450d7c3fc1ccb540b0a6a"),
    asset!("tinytranslate","ro_in.ttpack.gz",7017321,"dd78e7556135b70701809f05bb3b13768c814b47"),
    asset!("tinytranslate","ru.ttpack.gz",3397292,"e9bcefee2d9af13b1dda0a0dcb4a424c75a25312"),
    asset!("tinytranslate","ru_in.ttpack.gz",7020295,"00420ea08d4709ed69427ebb484431b1db45a616"),
    asset!("tinytranslate","sr.ttpack.gz",3392950,"9e1ba06226070e7309e2c884ff765e770f63c6d4"),
    asset!("tinytranslate","sr_in.ttpack.gz",7018944,"c8054c6984eca4818520bd8687ac3dbad40dd836"),
    asset!("tinytranslate","si.ttpack.gz",3400159,"800227557fddc90ce030fc526a53df5b921908f4"),
    asset!("tinytranslate","si_in.ttpack.gz",6970604,"1f8c9abed6e5eb448be3b41f5a40b25363391ae1"),
    asset!("tinytranslate","sk.ttpack.gz",3385979,"120cff22b81137b6a67349b196a69557c72f56b1"),
    asset!("tinytranslate","sk_in.ttpack.gz",7013771,"43801adeffeafbcc4e10eaaf8b850ab4f7ed2c21"),
    asset!("tinytranslate","sl.ttpack.gz",3380524,"049e80d7fb898878b0188e7024977feb998f78ea"),
    asset!("tinytranslate","sl_in.ttpack.gz",7000951,"0a36de2b2cc654650b93512ac821aaef4e24c13a"),
    asset!("tinytranslate","es.ttpack.gz",3374850,"e65607b7c7803eedfec46f1d19bf7c4746d33006"),
    asset!("tinytranslate","es_in.ttpack.gz",7002879,"0ddf0d323de4b42f52fb0fa2923da33aaf3ca088"),
    asset!("tinytranslate","sv.ttpack.gz",3386586,"db813d9357296e7da1aa8ed5ba61dcf96d1954fd"),
    asset!("tinytranslate","sv_in.ttpack.gz",7013392,"2f123a196b5b8ba1a5a02cb0bff88d892dfc8ef9"),
    asset!("tinyasr","tg.tzf.gz",36742404,"4890e8659d226ac50c34392eb592f522c1387aa7"),
    asset!("tinytranslate","tg.ttpack.gz",3395179,"cb0c1c58273e1fc3ba3fc3874a1adc205d223cb8"),
    asset!("tinytranslate","tg_in.ttpack.gz",7012117,"8d77ab418b2ef7a5e7686a39413433de2ea17dca"),
    asset!("tinytranslate","ta.ttpack.gz",3396960,"8b34f3279e3c857edbf5b7c04b82a76da8467a48"),
    asset!("tinytranslate","ta_in.ttpack.gz",6996051,"f0a9103cd8b9b95c5081b7c090dfb23d48be1284"),
    asset!("tinytranslate","tt.ttpack.gz",3396973,"25946591f914bb6057e79366affe14342e8d4d30"),
    asset!("tinytranslate","tt_in.ttpack.gz",7001421,"cb0c2e236c0a2a47dc9ed2ea333adb5019bb2beb"),
    asset!("tinytranslate","te.ttpack.gz",3405337,"fa6cb39aee667f8e4232abba44095eedeea2e102"),
    asset!("tinytranslate","te_in.ttpack.gz",6998664,"e98f8801cdab2fc6f865593dd70636dafc50cf56"),
    asset!("tinytranslate","th.ttpack.gz",3412928,"65b636a4f36ded38bb6455a714a45dc02527afc4"),
    asset!("tinytranslate","th_in.ttpack.gz",7017665,"b38bc757e190aa71f0dcb9a65477b66851251cfe"),
    asset!("tinytranslate","tr.ttpack.gz",3386264,"a127428ca3efd1ffea1fab11f2f4a07fd904b171"),
    asset!("tinytranslate","tr_in.ttpack.gz",6998549,"4e959a55c5a57222f015f43dc7f717c3bfa1a38e"),
    asset!("tinyasr","tk.tzf.gz",36778359,"4747052681da3087fc354083ac8924fad98e2e24"),
    asset!("tinytranslate","tk.ttpack.gz",3380901,"745a140450f726c7674691ad98e6a013e9d57a63"),
    asset!("tinytranslate","tk_in.ttpack.gz",6994813,"5a5097f1f4371b5e74a50a81eacd9edb21adcb30"),
    asset!("tinytranslate","uk.ttpack.gz",3388325,"9c367e46ee15213c4f2e8b1cf9951c05ace10cb6"),
    asset!("tinytranslate","uk_in.ttpack.gz",7006911,"d35da1fbb318f23a9e31df4742b8f054df25a35f"),
    asset!("tinytranslate","ur.ttpack.gz",3383618,"25270e3f9992b5c88e5f3a10d15588af2855f3ed"),
    asset!("tinytranslate","ur_in.ttpack.gz",7011668,"bb5ede7c26bb5374dea290873ba95fd8a976a84c"),
    asset!("tinyasr","uz.tzf.gz",34192850,"c401f86636f691edb358866ac1deafed68cc812f"),
    asset!("tinytranslate","uz.ttpack.gz",3391899,"f8405a9eec9d9b6bc2c30ade64e1c9d595a49531"),
    asset!("tinytranslate","uz_in.ttpack.gz",7009632,"d6120efbb597606d265ea7bf37e906a3fe8bac15"),
    asset!("tinyasr","vi.tzf.gz",36794081,"eeb9ddeb0ea627bf6e808eb1381d3c5a2d6fd790"),
    asset!("tinytranslate","vi.ttpack.gz",3367444,"12f7d5ad94e39ae5f2bcafb57e3233a084033bf0"),
    asset!("tinytranslate","vi_in.ttpack.gz",6990790,"efcbfe9681aa7fba0b03cc229a9295fec977dc34"),
];
pub fn path_for(root: &Path, a: &Asset) -> PathBuf { root.join(a.repo).join(a.name) }
pub fn assets_for(codes:&[String])->Vec<&'static Asset>{
    let mut wanted=std::collections::HashSet::<(&str,String)>::new();
    let mut add=|repo,name:String|{wanted.insert((repo,name));};
    add("tinyasr","silero_vad.onnx.gz".into());
    add("tinyasr","tinylid.bin.gz".into());
    let mut translation=false;
    for code in codes {
        if let Some(l)=crate::catalog::language(code){
            add("tinyasr",format!("{}.gz",l.asr_file));
            if l.code!="fa"{
                translation=true;
                add("tinytranslate",format!("{}.ttpack.gz",l.tt_code));
                add("tinytranslate",format!("{}_in.ttpack.gz",l.tt_code));
            }
        }
    }
    if translation{
        for name in ["core.ttpack.gz","fa.ttpack.gz","fa_out.ttpack.gz"]{add("tinytranslate",name.into());}
    }
    ASSETS.iter().filter(|a|wanted.contains(&(a.repo,a.name.to_owned()))).collect()
}
pub fn status(root: &Path,codes:&[String]) -> (usize,usize,u64,u64) {
    let assets=assets_for(codes);
    let mut ready=0; let mut bytes=0;
    for a in &assets {
        if fs::metadata(path_for(root,a)).map(|m|m.is_file() && m.len()==a.size as u64).unwrap_or(false) {ready+=1;bytes+=a.size as u64;}
    }
    (ready,assets.len(),bytes,assets.iter().map(|a|a.size as u64).sum())
}
pub fn cancelled(stop:&AtomicBool)->Result<()> { if stop.load(Ordering::Relaxed){Err("Cancelled".into())}else{Ok(())} }
fn valid(a:&Asset,buf:&[u8])->bool {
    if buf.len()!=a.size {return false;}
    let mut hasher=Sha1::new();
    hasher.update(format!("blob {}\0",buf.len()).as_bytes());hasher.update(buf);
    format!("{:x}",hasher.finalize())==a.sha
}
pub fn ensure(root:&Path,a:&Asset,stop:&AtomicBool,progress:impl Fn(f32))->Result<Vec<u8>> {
    cancelled(stop)?;
    let dest=path_for(root,a);
    if let Ok(buf)=fs::read(&dest) { if valid(a,&buf){progress(1.0);return Ok(buf);} }
    let parent=dest.parent().ok_or("Invalid model directory")?;
    fs::create_dir_all(parent).map_err(|e|e.to_string())?;
    let rev=if a.repo=="tinyasr"{ASR_REV}else{TT_REV};
    let url=format!("https://raw.githubusercontent.com/dkaraush/{}/{}/models/{}",a.repo,rev,a.name);
    let res=ureq::get(&url).timeout(Duration::from_secs(300)).call().map_err(|e|format!("Download {}: {e}",a.name))?;
    let mut reader=res.into_reader(); let mut buf=Vec::with_capacity(a.size); let mut chunk=[0u8;65536];
    loop { cancelled(stop)?; let n=reader.read(&mut chunk).map_err(|e|e.to_string())?;if n==0{break;}
        buf.extend_from_slice(&chunk[..n]);if buf.len()>a.size{return Err("Model size mismatch".into());}
        progress(buf.len() as f32/a.size as f32);
    }
    if !valid(a,&buf){return Err(format!("Checksum mismatch: {}",a.name));}
    let mut tmp=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;
    tmp.write_all(&buf).map_err(|e|e.to_string())?;
    tmp.persist(&dest).map_err(|e|e.error.to_string())?;
    progress(1.0);Ok(buf)
}
pub fn unpack(root:&Path,repo:&str,name:&str,stop:&AtomicBool)->Result<Vec<u8>> {
    let gz=format!("{name}.gz");
    let a=ASSETS.iter().find(|a|a.repo==repo&&a.name==gz).ok_or("Unknown model")?;
    let bytes=ensure(root,a,stop, |_| {})?;
    cancelled(stop)?;
    let mut out=Vec::new();GzDecoder::new(&bytes[..]).read_to_end(&mut out).map_err(|e|e.to_string())?;Ok(out)
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn japanese_and_shared_assets(){
        let ja=assets_for(&["ja".into()]);
        assert_eq!(ja.len(),8);
        for name in ["ja.tzf.gz","ja.ttpack.gz","ja_in.ttpack.gz","fa_out.ttpack.gz"]{
            assert!(ja.iter().any(|a|a.name==name));
        }
        assert!(!ja.iter().any(|a|a.name.starts_with("ru")));
        let defaults=assets_for(&crate::catalog::default_languages());
        assert_eq!(defaults.len(),10);
        assert_eq!(defaults.iter().filter(|a|a.name=="en-ru-uk.tzf.gz").count(),1);
        let both=assets_for(&["en".into(),"ru".into(),"ja".into()]);
        assert_eq!(both.len(),13);
        assert!(!assets_for(&["fa".into()]).iter().any(|a|a.repo=="tinytranslate"));
    }
    #[test]
    fn inventory_complete(){
        for l in crate::catalog::LANGUAGES {
            let a=assets_for(&[l.code.to_owned()]);
            assert!(a.iter().any(|a|a.name==format!("{}.gz",l.asr_file)));
            if l.code!="fa"{
                assert!(a.iter().any(|a|a.name==format!("{}.ttpack.gz",l.tt_code)));
                assert!(a.iter().any(|a|a.name==format!("{}_in.ttpack.gz",l.tt_code)));
            }
        }
    }
}
