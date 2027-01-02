# Changelog

## [1.7.3](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.7.2...v1.7.3) (2027-01-02)


### Bug Fixes

* **deps:** update rust crate anyhow to v1.0.106 ([#386](https://github.com/jrjohn/arcana-cloud-rust/issues/386)) ([96203f0](https://github.com/jrjohn/arcana-cloud-rust/commit/96203f01b0ee850d2f0cab9477e5391703275e1a))
* **deps:** update rust crate async-trait to v0.1.96 ([#376](https://github.com/jrjohn/arcana-cloud-rust/issues/376)) ([8ff4dc5](https://github.com/jrjohn/arcana-cloud-rust/commit/8ff4dc5e536f005f2cb87d63561308bbb7092803))
* make the README quick start work, main first in the build queue ([#383](https://github.com/jrjohn/arcana-cloud-rust/issues/383)) ([c41d40f](https://github.com/jrjohn/arcana-cloud-rust/commit/c41d40f51d3de503d5b69ac2461a03c8d29da5f3))

## [1.7.2](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.7.1...v1.7.2) (2026-12-30)


### Bug Fixes

* do not allow credentials with a wildcard CORS origin at the ingress ([#377](https://github.com/jrjohn/arcana-cloud-rust/issues/377)) ([67a025c](https://github.com/jrjohn/arcana-cloud-rust/commit/67a025cd9e2decb3489ae01b885883dc83ef8449))
* **k8s:** no Kubernetes API access for the pods, CI time limit without the wait ([#382](https://github.com/jrjohn/arcana-cloud-rust/issues/382)) ([9472ce5](https://github.com/jrjohn/arcana-cloud-rust/commit/9472ce5302467be4a4f26fd736641bb511a2c947))
* logging out ends the session ([#373](https://github.com/jrjohn/arcana-cloud-rust/issues/373)) ([afee70d](https://github.com/jrjohn/arcana-cloud-rust/commit/afee70d1bf4bd6462c1c6be91c7b4777ea4b9e99))

## [1.7.1](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.7.0...v1.7.1) (2026-12-26)


### Bug Fixes

* **security:** refuse example signing secrets at start-up ([#371](https://github.com/jrjohn/arcana-cloud-rust/issues/371)) ([7148ad4](https://github.com/jrjohn/arcana-cloud-rust/commit/7148ad4a0d32835adb1af345b6dfdd2c008c22c6))

## [1.7.0](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.6.5...v1.7.0) (2026-12-25)


### Features

* run WASM plugins in the server and test the Redis job backend ([#368](https://github.com/jrjohn/arcana-cloud-rust/issues/368)) ([b55187a](https://github.com/jrjohn/arcana-cloud-rust/commit/b55187a3ff8c94951e56928096fffd69ecc21065))


### Bug Fixes

* **deps:** update rust to v1.101.0 ([#369](https://github.com/jrjohn/arcana-cloud-rust/issues/369)) ([12db9ed](https://github.com/jrjohn/arcana-cloud-rust/commit/12db9ed4cad8e6f2c3907edf183cf412124b617a))

## [1.6.5](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.6.4...v1.6.5) (2026-12-24)


### Bug Fixes

* **deps:** update rust crate thiserror to v2.0.24 ([#366](https://github.com/jrjohn/arcana-cloud-rust/issues/366)) ([9ebe678](https://github.com/jrjohn/arcana-cloud-rust/commit/9ebe67888ba9e28528c9911b2292015a9a48afcb))
* **docker:** build on the same Debian release as the runtime image ([#365](https://github.com/jrjohn/arcana-cloud-rust/issues/365)) ([8bccd97](https://github.com/jrjohn/arcana-cloud-rust/commit/8bccd9786f7b1b376daa0304b31c35888ca44ca2))

## [1.6.4](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.6.3...v1.6.4) (2026-12-23)


### Bug Fixes

* **deps:** update rust crate axum-extra to v0.12.7 ([#360](https://github.com/jrjohn/arcana-cloud-rust/issues/360)) ([4d99fa6](https://github.com/jrjohn/arcana-cloud-rust/commit/4d99fa63a58e04bc09746547f1eae5534cd497bf))
* **deps:** update rust crate thiserror to v2.0.23 ([#363](https://github.com/jrjohn/arcana-cloud-rust/issues/363)) ([c46e04a](https://github.com/jrjohn/arcana-cloud-rust/commit/c46e04a4a69976ca2736be62b04fe6b6da1130dc))
* **deps:** update rust crate uuid to v1.30.0 ([#364](https://github.com/jrjohn/arcana-cloud-rust/issues/364)) ([24a5a47](https://github.com/jrjohn/arcana-cloud-rust/commit/24a5a4701d859791f2f5a07796b28bd49418af94))
* **deps:** update rust crate wasmtime to v52.0.1 ([#361](https://github.com/jrjohn/arcana-cloud-rust/issues/361)) ([ca56c38](https://github.com/jrjohn/arcana-cloud-rust/commit/ca56c38e163a317c348308c5c347ea7d723af63d))

## [1.6.3](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.6.2...v1.6.3) (2026-12-22)


### Bug Fixes

* **deps:** update dependency jrjohn/arcana-arch-qube to v0.7.7 ([#358](https://github.com/jrjohn/arcana-cloud-rust/issues/358)) ([3cfca87](https://github.com/jrjohn/arcana-cloud-rust/commit/3cfca87090eef445e0127c0eb38932270c076b14))
* **deps:** update rust crate wasmtime to v52 ([#355](https://github.com/jrjohn/arcana-cloud-rust/issues/355)) ([cd6da88](https://github.com/jrjohn/arcana-cloud-rust/commit/cd6da8871f2b4cc7649734b49a3c21c8a5e199f7))

## [1.6.2](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.6.1...v1.6.2) (2026-12-21)


### Bug Fixes

* **deps:** update rust crate wasmtime-wasi to v52 ([#356](https://github.com/jrjohn/arcana-cloud-rust/issues/356)) ([97e0954](https://github.com/jrjohn/arcana-cloud-rust/commit/97e0954bb082ee1ad9b5179d97e27ad8b09bab08))

## [1.6.1](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.6.0...v1.6.1) (2026-12-21)


### Bug Fixes

* **deps:** update rust crate tokio to v1.55.0 ([#352](https://github.com/jrjohn/arcana-cloud-rust/issues/352)) ([3de63ab](https://github.com/jrjohn/arcana-cloud-rust/commit/3de63ab11d53badd8751df0a54b48259bf19d3fb))

## [1.6.0](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.5.0...v1.6.0) (2026-12-20)


### Features

* **jobs:** 延遲工作、cron、去重、單一工作逾時轉正 ([#350](https://github.com/jrjohn/arcana-cloud-rust/issues/350)) ([680cc0d](https://github.com/jrjohn/arcana-cloud-rust/commit/680cc0d8a7061545175fed6ec6517f1763787958))

## [1.5.0](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.10...v1.5.0) (2026-12-20)


### Features

* 限流接上 REST/gRPC 入口、工作佇列指標真的記錄;README 拿掉未實作項目 ([#348](https://github.com/jrjohn/arcana-cloud-rust/issues/348)) ([12e9ab2](https://github.com/jrjohn/arcana-cloud-rust/commit/12e9ab2529f744fa12bbc48cfa2936eba6d64304))

## [1.4.10](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.9...v1.4.10) (2026-12-18)


### Bug Fixes

* **deps:** update rust crate wasmtime to v51.0.2 ([#346](https://github.com/jrjohn/arcana-cloud-rust/issues/346)) ([5bec57e](https://github.com/jrjohn/arcana-cloud-rust/commit/5bec57ead67e6a8ac904da9d3a33267b1ecf368f))

## [1.4.9](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.8...v1.4.9) (2026-12-17)


### Bug Fixes

* **deps:** update rust crate tonic-prost to v0.14.11 ([#343](https://github.com/jrjohn/arcana-cloud-rust/issues/343)) ([6fe89e6](https://github.com/jrjohn/arcana-cloud-rust/commit/6fe89e69329bd8cec567041890d52291d90295da))
* **deps:** update rust crate tonic-prost-build to v0.14.11 ([#344](https://github.com/jrjohn/arcana-cloud-rust/issues/344)) ([05f6145](https://github.com/jrjohn/arcana-cloud-rust/commit/05f6145f6056b90bcf0c70af605b39b05e3bc97e))

## [1.4.8](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.7...v1.4.8) (2026-12-16)


### Bug Fixes

* **deps:** update rust crate tonic to v0.14.11 ([#340](https://github.com/jrjohn/arcana-cloud-rust/issues/340)) ([38c163f](https://github.com/jrjohn/arcana-cloud-rust/commit/38c163f250413312892252d6c3915693020afa21))
* **deps:** update rust crate tonic-build to v0.14.11 ([#341](https://github.com/jrjohn/arcana-cloud-rust/issues/341)) ([ca2538c](https://github.com/jrjohn/arcana-cloud-rust/commit/ca2538c40b7b6ff61f848115e1ee8cdf92120ccd))

## [1.4.7](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.6...v1.4.7) (2026-12-15)


### Bug Fixes

* **deps:** update dependency jrjohn/arcana-arch-qube to v0.7.3 ([#338](https://github.com/jrjohn/arcana-cloud-rust/issues/338)) ([08ff4a0](https://github.com/jrjohn/arcana-cloud-rust/commit/08ff4a0d050b31c32e8ba7920c67acbef9e85994))

## [1.4.6](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.5...v1.4.6) (2026-12-15)


### Bug Fixes

* **deps:** update rust crate testcontainers to 0.29 ([#336](https://github.com/jrjohn/arcana-cloud-rust/issues/336)) ([a122c1c](https://github.com/jrjohn/arcana-cloud-rust/commit/a122c1c1b3090f9237a47f2160527df070d9fd8f))
* **deps:** update tokio-tracing monorepo ([#335](https://github.com/jrjohn/arcana-cloud-rust/issues/335)) ([369af1d](https://github.com/jrjohn/arcana-cloud-rust/commit/369af1d8b2fd0ee5a0dd5be78d26866537d05c61))

## [1.4.5](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.4...v1.4.5) (2026-12-14)


### Bug Fixes

* **deps:** update rust crate sha2 to 0.11 ([#333](https://github.com/jrjohn/arcana-cloud-rust/issues/333)) ([a3a63f2](https://github.com/jrjohn/arcana-cloud-rust/commit/a3a63f2fda5ad1dbabf677fc4ed2994385c5a1a0))
* **deps:** update rust crate tonic-prost-build to v0.14.10 ([#332](https://github.com/jrjohn/arcana-cloud-rust/issues/332)) ([c8aee2d](https://github.com/jrjohn/arcana-cloud-rust/commit/c8aee2d03dda6157b64ba6ae5497b474c23306b8))

## [1.4.4](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.3...v1.4.4) (2026-12-14)


### Bug Fixes

* **deps:** update rust crate tonic-build to v0.14.10 ([#329](https://github.com/jrjohn/arcana-cloud-rust/issues/329)) ([0eafe79](https://github.com/jrjohn/arcana-cloud-rust/commit/0eafe798e9675dd6d44d8b14677ee94cbdece4eb))
* **deps:** update rust crate tonic-prost to v0.14.10 ([#330](https://github.com/jrjohn/arcana-cloud-rust/issues/330)) ([fda791b](https://github.com/jrjohn/arcana-cloud-rust/commit/fda791b0b19e6fd98c5da50c1b90d40003b513ea))

## [1.4.3](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.2...v1.4.3) (2026-12-13)


### Bug Fixes

* **deps:** update rust crate tokio to v1.54.2 ([#326](https://github.com/jrjohn/arcana-cloud-rust/issues/326)) ([c97d52b](https://github.com/jrjohn/arcana-cloud-rust/commit/c97d52b71e2bd62295307ee264497abfa90eba3b))
* **deps:** update rust crate tonic to v0.14.10 ([#327](https://github.com/jrjohn/arcana-cloud-rust/issues/327)) ([896e8a5](https://github.com/jrjohn/arcana-cloud-rust/commit/896e8a598f620be613e4df475684cb563d9e7451))

## [1.4.2](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.1...v1.4.2) (2026-12-13)


### Bug Fixes

* **deps:** update rust crate chrono to v0.4.46 ([#323](https://github.com/jrjohn/arcana-cloud-rust/issues/323)) ([3921e1f](https://github.com/jrjohn/arcana-cloud-rust/commit/3921e1f042c7ab324b91f00f5246500d26847a8c))
* **deps:** update rust crate redis to v1.8.5 ([#324](https://github.com/jrjohn/arcana-cloud-rust/issues/324)) ([0bf7fdc](https://github.com/jrjohn/arcana-cloud-rust/commit/0bf7fdc6d6cdeb84cff040032bfc8dc9f4eaa43b))
* **grpc:** 強化層間 gRPC 存取控制 ([#319](https://github.com/jrjohn/arcana-cloud-rust/issues/319)) ([1b61d7a](https://github.com/jrjohn/arcana-cloud-rust/commit/1b61d7a80977100dea58c3b94c9b2ac1d672c2f6))

## [1.4.1](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.4.0...v1.4.1) (2026-12-12)


### Bug Fixes

* **deps:** update dependency jrjohn/arcana-arch-qube to v0.7.2 ([#315](https://github.com/jrjohn/arcana-cloud-rust/issues/315)) ([a2dc286](https://github.com/jrjohn/arcana-cloud-rust/commit/a2dc28606d682847f01084d97c7149955f0f1d69))
* **deps:** update rust crate hyper-util to v0.1.22 ([#317](https://github.com/jrjohn/arcana-cloud-rust/issues/317)) ([43f023c](https://github.com/jrjohn/arcana-cloud-rust/commit/43f023ca2a79830a628b369f4050d293219e2362))

## [1.4.0](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.14...v1.4.0) (2026-12-12)


### Features

* **resilience:** 把斷路器/重試/逾時接上跨層呼叫,WASM plugin 真的執行,README 逐條對帳 ([ae34674](https://github.com/jrjohn/arcana-cloud-rust/commit/ae346747ff8690db8b5d6c4f5d82630455c1a15e))
* **resilience:** 斷路器/重試/逾時接上跨層呼叫、WASM plugin 真的執行、README 逐條對帳 ([#313](https://github.com/jrjohn/arcana-cloud-rust/issues/313)) ([ae34674](https://github.com/jrjohn/arcana-cloud-rust/commit/ae346747ff8690db8b5d6c4f5d82630455c1a15e))

## [1.3.14](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.13...v1.3.14) (2026-12-09)


### Bug Fixes

* **deps:** update rust crate serde to v1.0.230 ([#311](https://github.com/jrjohn/arcana-cloud-rust/issues/311)) ([31b8d11](https://github.com/jrjohn/arcana-cloud-rust/commit/31b8d11f1c5fdc91192eea0d77ac825843eac331))

## [1.3.13](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.12...v1.3.13) (2026-12-08)


### Bug Fixes

* **deps:** update rust crate hyper to v1.13.1 ([#307](https://github.com/jrjohn/arcana-cloud-rust/issues/307)) ([663f7d3](https://github.com/jrjohn/arcana-cloud-rust/commit/663f7d317b3d46468c99f770118bb269f58275da))
* **deps:** update rust crate rcgen to v0.14.12 ([#308](https://github.com/jrjohn/arcana-cloud-rust/issues/308)) ([4c3581c](https://github.com/jrjohn/arcana-cloud-rust/commit/4c3581c45aabf9eb2c36b7fee58e79609d307318))

## [1.3.12](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.11...v1.3.12) (2026-12-07)


### Bug Fixes

* **deps:** update rust crate serde_json to v1.0.157 ([#305](https://github.com/jrjohn/arcana-cloud-rust/issues/305)) ([25ccd3a](https://github.com/jrjohn/arcana-cloud-rust/commit/25ccd3a2c2f20c162a3e6798540e605eba5b9739))

## [1.3.11](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.10...v1.3.11) (2026-12-07)


### Bug Fixes

* **deps:** update rust crate serde_json to v1.0.156 ([#302](https://github.com/jrjohn/arcana-cloud-rust/issues/302)) ([728255d](https://github.com/jrjohn/arcana-cloud-rust/commit/728255db6aa5d4219576cfc25c9e4350bab6f763))

## [1.3.10](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.9...v1.3.10) (2026-12-06)


### Bug Fixes

* **deps:** update busybox docker tag to v1.38 ([#299](https://github.com/jrjohn/arcana-cloud-rust/issues/299)) ([4c52bf6](https://github.com/jrjohn/arcana-cloud-rust/commit/4c52bf6d087cf82241c3ddf1a41a14cd8d6e3b8d))
* **deps:** update rust crate redis to v1.8.4 ([#298](https://github.com/jrjohn/arcana-cloud-rust/issues/298)) ([5e18316](https://github.com/jrjohn/arcana-cloud-rust/commit/5e18316761f01ef4958f9002f72a79e901d64078))

## [1.3.9](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.8...v1.3.9) (2026-12-06)


### Bug Fixes

* **image:** 1/26 → 0/0 critical/high ([#296](https://github.com/jrjohn/arcana-cloud-rust/issues/296)) ([152bcf8](https://github.com/jrjohn/arcana-cloud-rust/commit/152bcf8a80aef01442866edc82ff6fcf306f54d2))
* **image:** runtime 改 distroless cc-debian13,critical/high 1/26 → 0/0 ([152bcf8](https://github.com/jrjohn/arcana-cloud-rust/commit/152bcf8a80aef01442866edc82ff6fcf306f54d2))

## [1.3.8](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.7...v1.3.8) (2026-12-05)


### Bug Fixes

* **deps:** update rust crate rcgen to v0.14.11 ([#292](https://github.com/jrjohn/arcana-cloud-rust/issues/292)) ([a6dcba6](https://github.com/jrjohn/arcana-cloud-rust/commit/a6dcba6138c17fb02c4fde7e84a148eae2498f11))

## [1.3.7](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.6...v1.3.7) (2026-12-05)


### Bug Fixes

* **deps:** update rust crate wasmtime to v51.0.1 ([#293](https://github.com/jrjohn/arcana-cloud-rust/issues/293)) ([7263875](https://github.com/jrjohn/arcana-cloud-rust/commit/7263875c9ac99c4739513e0a564685cd7b51114d))

## [1.3.6](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.5...v1.3.6) (2026-12-03)


### Bug Fixes

* **security:** safe-qube 55.8 → 96.3 ([#289](https://github.com/jrjohn/arcana-cloud-rust/issues/289)) ([79bc42b](https://github.com/jrjohn/arcana-cloud-rust/commit/79bc42bae7b5d1e6657203637e938f2d8579a378))

## [1.3.5](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.4...v1.3.5) (2026-12-02)


### Bug Fixes

* **deps:** update rust crate metrics to v0.25.1 ([#286](https://github.com/jrjohn/arcana-cloud-rust/issues/286)) ([21cb0e3](https://github.com/jrjohn/arcana-cloud-rust/commit/21cb0e31f29b1b42716f4a2fc6ef0fed17187e2d))

## [1.3.4](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.3...v1.3.4) (2026-12-01)


### Bug Fixes

* **deps:** update rust crate metrics-exporter-prometheus to 0.19 ([#283](https://github.com/jrjohn/arcana-cloud-rust/issues/283)) ([7f4baef](https://github.com/jrjohn/arcana-cloud-rust/commit/7f4baef1f164d59a5dcc9c05bd30d91a316009f6))
* **deps:** update rust crate rcgen to 0.14 ([#284](https://github.com/jrjohn/arcana-cloud-rust/issues/284)) ([754fa98](https://github.com/jrjohn/arcana-cloud-rust/commit/754fa98c6d82892fe9480fedaa2001772be42e92))

## [1.3.3](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.2...v1.3.3) (2026-12-01)


### Bug Fixes

* **deps:** update rust crate metrics to 0.25 ([#280](https://github.com/jrjohn/arcana-cloud-rust/issues/280)) ([68afc8f](https://github.com/jrjohn/arcana-cloud-rust/commit/68afc8f91f729beb894013993e72997dcc4edeed))
* **deps:** update rust docker tag to v1.100.1 ([#279](https://github.com/jrjohn/arcana-cloud-rust/issues/279)) ([16479fa](https://github.com/jrjohn/arcana-cloud-rust/commit/16479fafb6c9c300519e95771c394ddb69ccde48))

## [1.3.2](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.1...v1.3.2) (2026-11-28)


### Bug Fixes

* **deps:** update rust to v1.100.1 ([#273](https://github.com/jrjohn/arcana-cloud-rust/issues/273)) ([b4bc96a](https://github.com/jrjohn/arcana-cloud-rust/commit/b4bc96a88e306e98dbfb060c5fd0c175c8b21303))

## [1.3.1](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.3.0...v1.3.1) (2026-11-27)


### Bug Fixes

* **deps:** update rust crate shaku to v0.6.4 ([#270](https://github.com/jrjohn/arcana-cloud-rust/issues/270)) ([ea7dcc9](https://github.com/jrjohn/arcana-cloud-rust/commit/ea7dcc97765db3d9e246e5d48ba73cb7aec8c81a))

## [1.3.0](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.2.0...v1.3.0) (2026-11-26)


### Features

* enforce arch-check locally (Claude Code Stop hook + pre-push) ([#267](https://github.com/jrjohn/arcana-cloud-rust/issues/267)) ([65a9d55](https://github.com/jrjohn/arcana-cloud-rust/commit/65a9d55bcdcdb3d4242cc9820ff088a02e67964a))


### Bug Fixes

* **deps:** update rust crate toml to v1.2.3 ([#268](https://github.com/jrjohn/arcana-cloud-rust/issues/268)) ([fecccd6](https://github.com/jrjohn/arcana-cloud-rust/commit/fecccd615aabad6957b84fd472ea83c7b4d9ba94))

## [1.2.0](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.64...v1.2.0) (2026-11-24)


### Features

* make the template self-explaining to AI coding agents ([#257](https://github.com/jrjohn/arcana-cloud-rust/issues/257)) ([8daa75d](https://github.com/jrjohn/arcana-cloud-rust/commit/8daa75d553e029fd9a5260b5d78364ba4d985247))

## [1.1.64](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.63...v1.1.64) (2026-11-24)


### Bug Fixes

* **deps:** update rust crate hyper to v1.13.0 ([#261](https://github.com/jrjohn/arcana-cloud-rust/issues/261)) ([78fa801](https://github.com/jrjohn/arcana-cloud-rust/commit/78fa8019203daa3d991a85afb4be1637c615d67e))
* **deps:** update rust crate redis to v1.8.3 ([#260](https://github.com/jrjohn/arcana-cloud-rust/issues/260)) ([d60cd20](https://github.com/jrjohn/arcana-cloud-rust/commit/d60cd20fbba7f01a5bd015a7911db5dfa976c7d0))

## [1.1.63](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.62...v1.1.63) (2026-11-23)


### Bug Fixes

* **deps:** update rust crate anyhow to v1.0.105 ([#258](https://github.com/jrjohn/arcana-cloud-rust/issues/258)) ([2aba5fb](https://github.com/jrjohn/arcana-cloud-rust/commit/2aba5fbf01044aa73c9c25fcf9e50eb882e3c15b))

## [1.1.62](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.61...v1.1.62) (2026-11-22)


### Bug Fixes

* **deps:** update rust crate url to v2.5.9 ([#255](https://github.com/jrjohn/arcana-cloud-rust/issues/255)) ([0e6ab75](https://github.com/jrjohn/arcana-cloud-rust/commit/0e6ab758b39cbc88be821f89dbd77ad154ca68ee))

## [1.1.61](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.60...v1.1.61) (2026-11-22)


### Bug Fixes

* **deps:** update rust crate jsonwebtoken to v12 ([#234](https://github.com/jrjohn/arcana-cloud-rust/issues/234)) ([eeed073](https://github.com/jrjohn/arcana-cloud-rust/commit/eeed0732ec58fc472766224f715367248cfd06dd))

## [1.1.60](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.59...v1.1.60) (2026-11-21)


### Bug Fixes

* **deps:** update rust crate toml to v1.2.2 ([#252](https://github.com/jrjohn/arcana-cloud-rust/issues/252)) ([923f673](https://github.com/jrjohn/arcana-cloud-rust/commit/923f6738adb508e5bb910e81da977ea770ec69b6))

## [1.1.59](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.58...v1.1.59) (2026-11-21)


### Bug Fixes

* **deps:** update rust crate wasmtime-wasi to v51 ([#250](https://github.com/jrjohn/arcana-cloud-rust/issues/250)) ([87d42c1](https://github.com/jrjohn/arcana-cloud-rust/commit/87d42c1e692fbda7e1b9c5746ec45c455b168122))

## [1.1.58](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.57...v1.1.58) (2026-11-20)


### Bug Fixes

* **deps:** update rust crate wasmtime to v51 ([#248](https://github.com/jrjohn/arcana-cloud-rust/issues/248)) ([aef10e7](https://github.com/jrjohn/arcana-cloud-rust/commit/aef10e71a5964ab128f4432cf68566d7cd8c5783))

## [1.1.57](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.56...v1.1.57) (2026-11-19)


### Bug Fixes

* **deps:** update rust crate wasmtime to v50.0.3 ([#246](https://github.com/jrjohn/arcana-cloud-rust/issues/246)) ([d3ea97d](https://github.com/jrjohn/arcana-cloud-rust/commit/d3ea97dea6f7db6e852bc1e8e9ad2f05722546e5))

## [1.1.56](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.55...v1.1.56) (2026-11-18)


### Bug Fixes

* **deps:** update rust crate wasmtime to v50.0.2 ([#244](https://github.com/jrjohn/arcana-cloud-rust/issues/244)) ([6453616](https://github.com/jrjohn/arcana-cloud-rust/commit/6453616ce486ef391b76fa30a032a5692a7c534e))

## [1.1.55](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.54...v1.1.55) (2026-11-18)


### Bug Fixes

* **ci:** 暫存容器 trap EXIT 清理並刪除 volume ([#237](https://github.com/jrjohn/arcana-cloud-rust/issues/237)) ([df552cd](https://github.com/jrjohn/arcana-cloud-rust/commit/df552cd0659815fb6f3e0926465591fca52df80e))

## [1.1.54](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.53...v1.1.54) (2026-11-17)


### Bug Fixes

* **deps:** update rust crate uuid to v1.29.3 ([#240](https://github.com/jrjohn/arcana-cloud-rust/issues/240)) ([f33d259](https://github.com/jrjohn/arcana-cloud-rust/commit/f33d259ff6efb3d46a6296123d19bb976b4dc6c5))

## [1.1.53](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.52...v1.1.53) (2026-11-17)


### Bug Fixes

* **deps:** update rust crate redis to v1.8.2 ([#238](https://github.com/jrjohn/arcana-cloud-rust/issues/238)) ([438832c](https://github.com/jrjohn/arcana-cloud-rust/commit/438832cc238ae69a036712ac714e079b4ccb4f66))

## [1.1.52](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.51...v1.1.52) (2026-11-17)


### Bug Fixes

* **deps:** update rust docker tag to v1.100.0 ([#230](https://github.com/jrjohn/arcana-cloud-rust/issues/230)) ([e40c3dc](https://github.com/jrjohn/arcana-cloud-rust/commit/e40c3dc8534e927ca7536b22a6cbc2a00fedcb03))

## [1.1.51](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.50...v1.1.51) (2026-11-13)


### Bug Fixes

* **deps:** update rust to v1.100.0 ([#232](https://github.com/jrjohn/arcana-cloud-rust/issues/232)) ([7ab591d](https://github.com/jrjohn/arcana-cloud-rust/commit/7ab591d6fc814bc5fb1e0a9025be6b5b30f49205))

## [1.1.50](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.49...v1.1.50) (2026-11-13)


### Bug Fixes

* **deps:** update tokio-prost monorepo to v0.14.6 ([#229](https://github.com/jrjohn/arcana-cloud-rust/issues/229)) ([a2578bc](https://github.com/jrjohn/arcana-cloud-rust/commit/a2578bc6d46bea7f2828f3a43866ac7143630292))

## [1.1.49](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.48...v1.1.49) (2026-11-10)


### Bug Fixes

* **deps:** update tokio-prost monorepo to v0.14.5 ([#227](https://github.com/jrjohn/arcana-cloud-rust/issues/227)) ([0b93f54](https://github.com/jrjohn/arcana-cloud-rust/commit/0b93f544201e40e138f38d5fdb04cf32018dd485))

## [1.1.48](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.47...v1.1.48) (2026-11-09)


### Bug Fixes

* **deps:** update rust crate uuid to v1.29.2 ([#225](https://github.com/jrjohn/arcana-cloud-rust/issues/225)) ([518e95e](https://github.com/jrjohn/arcana-cloud-rust/commit/518e95edae47b7f3b54e6731779c21bb31eede3d))

## [1.1.47](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.46...v1.1.47) (2026-11-07)


### Bug Fixes

* **deps:** update rust crate uuid to v1.29.1 ([#223](https://github.com/jrjohn/arcana-cloud-rust/issues/223)) ([ceed3f0](https://github.com/jrjohn/arcana-cloud-rust/commit/ceed3f05165ade9b1e380f96dc1a749b8518dbbd))

## [1.1.46](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.45...v1.1.46) (2026-11-06)


### Bug Fixes

* **deps:** update rust crate toml to v1.2.1 ([#221](https://github.com/jrjohn/arcana-cloud-rust/issues/221)) ([fc32a7d](https://github.com/jrjohn/arcana-cloud-rust/commit/fc32a7d84367fca7ae1db6488ba5accfa0920d96))

## [1.1.45](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.44...v1.1.45) (2026-11-04)


### Bug Fixes

* **deps:** update rust crate toml to v1.2.0 ([#218](https://github.com/jrjohn/arcana-cloud-rust/issues/218)) ([cdadbba](https://github.com/jrjohn/arcana-cloud-rust/commit/cdadbbad2db1085911fe7b9cff6396f0a9eb678d))

## [1.1.44](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.43...v1.1.44) (2026-10-31)


### Bug Fixes

* **deps:** update rust crate wasmtime-wasi to v50.0.1 ([#216](https://github.com/jrjohn/arcana-cloud-rust/issues/216)) ([0d1cf04](https://github.com/jrjohn/arcana-cloud-rust/commit/0d1cf04d2a12c04f392c21600bf8664101874cfc))

## [1.1.43](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.42...v1.1.43) (2026-10-31)


### Bug Fixes

* **deps:** update rust crate redis to v1.8.1 ([#214](https://github.com/jrjohn/arcana-cloud-rust/issues/214)) ([61d2e1e](https://github.com/jrjohn/arcana-cloud-rust/commit/61d2e1eff55938856437375c7c07ea6ecd210759))
* **deps:** update rust crate tonic-prost to v0.14.9 ([#211](https://github.com/jrjohn/arcana-cloud-rust/issues/211)) ([fc47435](https://github.com/jrjohn/arcana-cloud-rust/commit/fc47435f01ddca2c8a35cf2b9b47fadebea19608))

## [1.1.42](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.41...v1.1.42) (2026-10-30)


### Bug Fixes

* **deps:** update rust crate tonic-prost-build to v0.14.9 ([#212](https://github.com/jrjohn/arcana-cloud-rust/issues/212)) ([34e2b36](https://github.com/jrjohn/arcana-cloud-rust/commit/34e2b36f7802a375aa8edeeff406312473056e0d))

## [1.1.41](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.40...v1.1.41) (2026-10-30)


### Bug Fixes

* **deps:** update rust crate tonic to v0.14.9 ([#208](https://github.com/jrjohn/arcana-cloud-rust/issues/208)) ([41b887a](https://github.com/jrjohn/arcana-cloud-rust/commit/41b887a20036cf60b284e050a4ce70a6482d597b))
* **deps:** update rust crate tonic-build to v0.14.9 ([#209](https://github.com/jrjohn/arcana-cloud-rust/issues/209)) ([d68be70](https://github.com/jrjohn/arcana-cloud-rust/commit/d68be70d22ffae997b5930255e7d0ea915dd4acb))

## [1.1.40](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.39...v1.1.40) (2026-10-28)


### Bug Fixes

* **deps:** update rust crate tonic-prost to v0.14.8 ([#204](https://github.com/jrjohn/arcana-cloud-rust/issues/204)) ([01612ea](https://github.com/jrjohn/arcana-cloud-rust/commit/01612ea8a5d981421865a646123b53a043efa494))

## [1.1.39](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.38...v1.1.39) (2026-10-28)


### Bug Fixes

* **deps:** update rust crate tonic-prost-build to v0.14.8 ([#205](https://github.com/jrjohn/arcana-cloud-rust/issues/205)) ([bd042ee](https://github.com/jrjohn/arcana-cloud-rust/commit/bd042ee1c747a4a892373f2cc85f19bd03766a79))

## [1.1.38](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.37...v1.1.38) (2026-10-28)


### Bug Fixes

* **deps:** update rust crate tonic to v0.14.8 ([#201](https://github.com/jrjohn/arcana-cloud-rust/issues/201)) ([a8c25b2](https://github.com/jrjohn/arcana-cloud-rust/commit/a8c25b29dedfeeb8e7381f5ac5013c1a96b3840a))
* **deps:** update rust crate tonic-build to v0.14.8 ([#202](https://github.com/jrjohn/arcana-cloud-rust/issues/202)) ([5cd4d17](https://github.com/jrjohn/arcana-cloud-rust/commit/5cd4d176c1e6b14fa62a403f5a2b62fba8998348))

## [1.1.37](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.36...v1.1.37) (2026-10-27)


### Bug Fixes

* **deps:** update rust crate tonic to v0.14.7 ([#198](https://github.com/jrjohn/arcana-cloud-rust/issues/198)) ([73c1c33](https://github.com/jrjohn/arcana-cloud-rust/commit/73c1c33f9751e3832c4435ba1651c7510a333095))
* **deps:** update rust crate tonic-build to v0.14.7 ([#199](https://github.com/jrjohn/arcana-cloud-rust/issues/199)) ([c5cbd26](https://github.com/jrjohn/arcana-cloud-rust/commit/c5cbd2610645e34b5d794963e4db07af0414ed46))

## [1.1.36](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.35...v1.1.36) (2026-10-23)


### Bug Fixes

* **deps:** update rust crate redis to v1.8.0 ([#195](https://github.com/jrjohn/arcana-cloud-rust/issues/195)) ([a09b3ef](https://github.com/jrjohn/arcana-cloud-rust/commit/a09b3ef338731aa6d75b16ab4842093c6fc4ad55))
* **deps:** update rust crate uuid to v1.29.0 ([#196](https://github.com/jrjohn/arcana-cloud-rust/issues/196)) ([f91d9ad](https://github.com/jrjohn/arcana-cloud-rust/commit/f91d9ad29051992f0eaa1af97a4d52f261598c62))

## [1.1.35](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.34...v1.1.35) (2026-10-22)


### Bug Fixes

* **deps:** update rust crate parking_lot to 0.13 ([#193](https://github.com/jrjohn/arcana-cloud-rust/issues/193)) ([99786bf](https://github.com/jrjohn/arcana-cloud-rust/commit/99786bff82ea23b810dac014f955f64ce93d4ced))

## [1.1.34](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.33...v1.1.34) (2026-10-22)


### Bug Fixes

* **deps:** update mysql docker tag to v26.10 ([#191](https://github.com/jrjohn/arcana-cloud-rust/issues/191)) ([6e16858](https://github.com/jrjohn/arcana-cloud-rust/commit/6e1685849c575d517be9f2a39b80caf951e2b925))
* **deps:** update rust crate tokio to v1.54.1 ([#190](https://github.com/jrjohn/arcana-cloud-rust/issues/190)) ([55d5a1c](https://github.com/jrjohn/arcana-cloud-rust/commit/55d5a1c34c6c9b1a2223076f993852723a7cb331))

## [1.1.33](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.32...v1.1.33) (2026-10-21)


### Bug Fixes

* **deps:** update rust crate utoipa-swagger-ui to v10.0.2 ([#188](https://github.com/jrjohn/arcana-cloud-rust/issues/188)) ([aa8a472](https://github.com/jrjohn/arcana-cloud-rust/commit/aa8a4720964869ea19611f00516ce43a4552dbf4))
* **deps:** update rust crate wasmtime to v50 ([#185](https://github.com/jrjohn/arcana-cloud-rust/issues/185)) ([72238b1](https://github.com/jrjohn/arcana-cloud-rust/commit/72238b1360ff4e4e34814b790b5f5afe8b6ba358))

## [1.1.32](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.31...v1.1.32) (2026-10-21)


### Bug Fixes

* **deps:** update rust crate wasmtime-wasi to v50 ([#186](https://github.com/jrjohn/arcana-cloud-rust/issues/186)) ([39c9223](https://github.com/jrjohn/arcana-cloud-rust/commit/39c9223fd0e52cb85de03d16d6293fb912f6cd35))

## [1.1.31](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.30...v1.1.31) (2026-10-20)


### Bug Fixes

* **deps:** update rust crate tokio to v1.54.0 ([#183](https://github.com/jrjohn/arcana-cloud-rust/issues/183)) ([84ddada](https://github.com/jrjohn/arcana-cloud-rust/commit/84ddadab34668949384f2b65ee251df11908202f))
* **deps:** update rust crate wasmtime-wasi to v49.0.4 ([#182](https://github.com/jrjohn/arcana-cloud-rust/issues/182)) ([b5ec0bd](https://github.com/jrjohn/arcana-cloud-rust/commit/b5ec0bd4b1a9c87b14e2875a75b5696dcec23552))

## [1.1.30](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.29...v1.1.30) (2026-10-18)


### Bug Fixes

* **ci:** revert rust docker base image to 1.99.0, 1.99.1 breaks aws-lc-sys build ([4ea4ce3](https://github.com/jrjohn/arcana-cloud-rust/commit/4ea4ce3de50fb71f93a9ef1d0beec8438275bebe))
* **deps:** update rust docker tag to v1.99.1 ([#181](https://github.com/jrjohn/arcana-cloud-rust/issues/181)) ([c01be13](https://github.com/jrjohn/arcana-cloud-rust/commit/c01be13189264830ab8a4edaa1498ef044080abe))

## [1.1.29](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.28...v1.1.29) (2026-10-17)


### Bug Fixes

* **deps:** update rust docker tag to v1.99.1 ([#177](https://github.com/jrjohn/arcana-cloud-rust/issues/177)) ([d8c1813](https://github.com/jrjohn/arcana-cloud-rust/commit/d8c1813123913d57fd36b57b788466715e00a448))
* **deps:** update rust to v1.99.1 ([#178](https://github.com/jrjohn/arcana-cloud-rust/issues/178)) ([15541bf](https://github.com/jrjohn/arcana-cloud-rust/commit/15541bfd636eb7194edd24b3fa978726693747e1))

## [1.1.28](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.27...v1.1.28) (2026-10-14)


### Bug Fixes

* **deps:** update rust crate wasmtime-wasi to v49.0.3 ([#175](https://github.com/jrjohn/arcana-cloud-rust/issues/175)) ([64c8921](https://github.com/jrjohn/arcana-cloud-rust/commit/64c892157640b42299e9b1bfad2ddab47ee1790f))

## [1.1.27](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.26...v1.1.27) (2026-10-13)


### Bug Fixes

* **deps:** update rust crate tokio to v1.53.3 ([#173](https://github.com/jrjohn/arcana-cloud-rust/issues/173)) ([dc51de4](https://github.com/jrjohn/arcana-cloud-rust/commit/dc51de4d3093dbf7f2f823fc35a469137f23963d))

## [1.1.26](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.25...v1.1.26) (2026-10-11)


### Bug Fixes

* **deps:** update rust crate serde_json to v1.0.154 ([#171](https://github.com/jrjohn/arcana-cloud-rust/issues/171)) ([03b2a91](https://github.com/jrjohn/arcana-cloud-rust/commit/03b2a91f571798764952951eb994bba1da91fc15))

## [1.1.25](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.24...v1.1.25) (2026-10-10)


### Bug Fixes

* **deps:** update rust crate serde_json to v1.0.152 ([#169](https://github.com/jrjohn/arcana-cloud-rust/issues/169)) ([6b1ed28](https://github.com/jrjohn/arcana-cloud-rust/commit/6b1ed28d429b0ea5697809625f204ea0e69f3ec1))

## [1.1.24](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.23...v1.1.24) (2026-10-10)


### Bug Fixes

* **deps:** update rust crate uuid to v1.28.0 ([#167](https://github.com/jrjohn/arcana-cloud-rust/issues/167)) ([38187b8](https://github.com/jrjohn/arcana-cloud-rust/commit/38187b81e4537a28bc4b9edc50d1da3eda82ec4d))

## [1.1.23](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.22...v1.1.23) (2026-10-10)


### Bug Fixes

* **deps:** update opentelemetry-rust monorepo to v0.33.1 ([#165](https://github.com/jrjohn/arcana-cloud-rust/issues/165)) ([77896e0](https://github.com/jrjohn/arcana-cloud-rust/commit/77896e0999021106976e9a4cb1a43ef8c5e452e9))

## [1.1.22](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.21...v1.1.22) (2026-10-09)


### Bug Fixes

* **deps:** update rust crate toml to v1.1.8 ([#163](https://github.com/jrjohn/arcana-cloud-rust/issues/163)) ([6576c96](https://github.com/jrjohn/arcana-cloud-rust/commit/6576c96d2ef0a67c406df7621a8b6eaaa4627e96))

## [1.1.21](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.20...v1.1.21) (2026-10-08)


### Bug Fixes

* **deps:** update rust crate toml to v1.1.7 ([#161](https://github.com/jrjohn/arcana-cloud-rust/issues/161)) ([660eaa0](https://github.com/jrjohn/arcana-cloud-rust/commit/660eaa0e8c87f6767aafeec659f4f1651f580d27))

## [1.1.20](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.19...v1.1.20) (2026-10-06)


### Bug Fixes

* **deps:** update rust crate hyper to v1.12.0 ([#159](https://github.com/jrjohn/arcana-cloud-rust/issues/159)) ([43b3d1b](https://github.com/jrjohn/arcana-cloud-rust/commit/43b3d1b5f840ce1a460f525936cb83db82ad6dfe))

## [1.1.19](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.18...v1.1.19) (2026-10-04)


### Bug Fixes

* **deps:** update rust crate uuid to v1.27.0 ([#157](https://github.com/jrjohn/arcana-cloud-rust/issues/157)) ([5f6279a](https://github.com/jrjohn/arcana-cloud-rust/commit/5f6279abb011db826345bdb060cb52abb03465da))

## [1.1.18](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.17...v1.1.18) (2026-10-04)


### Bug Fixes

* **deps:** update rust crate tokio to v1.53.2 ([#154](https://github.com/jrjohn/arcana-cloud-rust/issues/154)) ([2dbcb95](https://github.com/jrjohn/arcana-cloud-rust/commit/2dbcb95bf8e1744452d3e7e96309c803a4097cfe))
* **deps:** update rust crate wasmtime-wasi to v49.0.2 ([#155](https://github.com/jrjohn/arcana-cloud-rust/issues/155)) ([a21dd96](https://github.com/jrjohn/arcana-cloud-rust/commit/a21dd9667eb56f4752b379d320c9b5c983e41e2b))

## [1.1.17](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.16...v1.1.17) (2026-10-04)


### Bug Fixes

* **deps:** update rust crate testcontainers to 0.28 ([#150](https://github.com/jrjohn/arcana-cloud-rust/issues/150)) ([d3c2b25](https://github.com/jrjohn/arcana-cloud-rust/commit/d3c2b2560155c23c2a54ae9c3c226af11af816e7))

## [1.1.16](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.15...v1.1.16) (2026-10-04)


### Bug Fixes

* **deps:** update rust docker tag to v1.99.0 ([#151](https://github.com/jrjohn/arcana-cloud-rust/issues/151)) ([bc954a0](https://github.com/jrjohn/arcana-cloud-rust/commit/bc954a0ca8471079f1c0de0a88d7e565e9385fbe))

## [1.1.15](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.14...v1.1.15) (2026-10-01)


### Bug Fixes

* **deps:** update rust crate uuid to v1.26.1 ([#148](https://github.com/jrjohn/arcana-cloud-rust/issues/148)) ([8d49621](https://github.com/jrjohn/arcana-cloud-rust/commit/8d49621b463e14f512ccba0abe8fe6373c690b70))

## [1.1.14](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.13...v1.1.14) (2026-10-01)


### Bug Fixes

* **deps:** update rust crate config to v0.15.27 ([#145](https://github.com/jrjohn/arcana-cloud-rust/issues/145)) ([20d62aa](https://github.com/jrjohn/arcana-cloud-rust/commit/20d62aaa7834562b2641570d0714c95c4ec4a70a))
* **deps:** update rust crate jsonwebtoken to v11.1.0 ([#146](https://github.com/jrjohn/arcana-cloud-rust/issues/146)) ([9870334](https://github.com/jrjohn/arcana-cloud-rust/commit/987033454e1afd4943f41d60ab0c957953d988c6))

## [1.1.13](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.12...v1.1.13) (2026-10-01)


### Bug Fixes

* **deps:** update opentelemetry-rust monorepo to 0.33 ([#142](https://github.com/jrjohn/arcana-cloud-rust/issues/142)) ([62f416e](https://github.com/jrjohn/arcana-cloud-rust/commit/62f416e4ac5fbb940cd5e816434c00840e7cd195))
* **deps:** update rust crate argon2 to 0.6 ([#143](https://github.com/jrjohn/arcana-cloud-rust/issues/143)) ([5f4ff00](https://github.com/jrjohn/arcana-cloud-rust/commit/5f4ff00c10a0c7967ed491e36baeaa311a8bf130))

## [1.1.12](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.11...v1.1.12) (2026-09-26)


### Bug Fixes

* **deps:** update rust docker tag to v1.98.1 ([#139](https://github.com/jrjohn/arcana-cloud-rust/issues/139)) ([7258074](https://github.com/jrjohn/arcana-cloud-rust/commit/7258074d3267b10102eda7a6af5d362e27cfc735))
* **deps:** update rust to v1.98.1 ([#140](https://github.com/jrjohn/arcana-cloud-rust/issues/140)) ([2e3d857](https://github.com/jrjohn/arcana-cloud-rust/commit/2e3d8571c8e5f1faa60301634b0cde843108f680))

## [1.1.11](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.10...v1.1.11) (2026-09-25)


### Bug Fixes

* **deps:** update rust crate redis to v1.7.1 ([#136](https://github.com/jrjohn/arcana-cloud-rust/issues/136)) ([a721b7a](https://github.com/jrjohn/arcana-cloud-rust/commit/a721b7a3cdb2494499061d00a701c0d313e40c2d))
* **deps:** update rust crate tokio-test to v0.4.6 ([#137](https://github.com/jrjohn/arcana-cloud-rust/issues/137)) ([0f2961f](https://github.com/jrjohn/arcana-cloud-rust/commit/0f2961ff8484cbd0758d47d736a4875d9c773081))

## [1.1.10](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.9...v1.1.10) (2026-09-25)


### Bug Fixes

* **deps:** update rust crate hyper-util to v0.1.21 ([#133](https://github.com/jrjohn/arcana-cloud-rust/issues/133)) ([26f7e5d](https://github.com/jrjohn/arcana-cloud-rust/commit/26f7e5d8bcd910cba56a2f06316b1958c10ceb12))
* **deps:** update rust crate wasmtime-wasi to v49.0.1 ([#134](https://github.com/jrjohn/arcana-cloud-rust/issues/134)) ([b20dc1a](https://github.com/jrjohn/arcana-cloud-rust/commit/b20dc1a1bc41ddfa01eb019e179130ad35d96c76))

## [1.1.9](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.8...v1.1.9) (2026-09-24)


### Bug Fixes

* **deps:** update rust crate thiserror to v2.0.21 ([#131](https://github.com/jrjohn/arcana-cloud-rust/issues/131)) ([9b6d713](https://github.com/jrjohn/arcana-cloud-rust/commit/9b6d713680ebe3799c93c4bbcae4f318a378d887))
* **deps:** update utoipa monorepo ([930377b](https://github.com/jrjohn/arcana-cloud-rust/commit/930377be5ff07d94a35cf18dd1dce72afdb8d683))
* **deps:** update utoipa monorepo (major) ([#130](https://github.com/jrjohn/arcana-cloud-rust/issues/130)) ([930377b](https://github.com/jrjohn/arcana-cloud-rust/commit/930377be5ff07d94a35cf18dd1dce72afdb8d683))

## [1.1.8](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.7...v1.1.8) (2026-09-24)


### Bug Fixes

* **deps:** update rust crate config to v0.15.26 ([#124](https://github.com/jrjohn/arcana-cloud-rust/issues/124)) ([3e5ff20](https://github.com/jrjohn/arcana-cloud-rust/commit/3e5ff20dff4ee8916f32337f48bbd35ea40f6d82))

## [1.1.7](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.6...v1.1.7) (2026-09-23)


### Bug Fixes

* **deps:** update rust crate wasmtime to v49 ([#118](https://github.com/jrjohn/arcana-cloud-rust/issues/118)) ([0b0182c](https://github.com/jrjohn/arcana-cloud-rust/commit/0b0182cc54ef0ead234a6b26a0f1390786db4759))
* **deps:** update rust crate wasmtime-wasi to v49 ([#119](https://github.com/jrjohn/arcana-cloud-rust/issues/119)) ([22abfe9](https://github.com/jrjohn/arcana-cloud-rust/commit/22abfe94a4c5dad6172302b1d624f26bb3e42b89))

## [1.1.6](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.5...v1.1.6) (2026-09-22)


### Bug Fixes

* **deps:** update rust crate toml to v1.1.6 ([#115](https://github.com/jrjohn/arcana-cloud-rust/issues/115)) ([c0fa650](https://github.com/jrjohn/arcana-cloud-rust/commit/c0fa650127eb310fc34f0b1aa542dfe83fc1c3bf))
* **deps:** update rust crate tower-http to v0.7.1 ([#116](https://github.com/jrjohn/arcana-cloud-rust/issues/116)) ([a330b86](https://github.com/jrjohn/arcana-cloud-rust/commit/a330b86729237bd83ff2957c6ebe59d5d876407a))

## [1.1.5](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.4...v1.1.5) (2026-09-21)


### Bug Fixes

* **deps:** update rust crate reqwest to v0.13.5 ([#112](https://github.com/jrjohn/arcana-cloud-rust/issues/112)) ([3d1e0d3](https://github.com/jrjohn/arcana-cloud-rust/commit/3d1e0d3c7626991ab7ab8682f7c957cb299b9aaa))
* **deps:** update rust crate thiserror to v2.0.20 ([#113](https://github.com/jrjohn/arcana-cloud-rust/issues/113)) ([48cd23e](https://github.com/jrjohn/arcana-cloud-rust/commit/48cd23e7c536b387579ba85e44ab1db5fe1c36e4))

## [1.1.4](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.3...v1.1.4) (2026-09-21)


### Bug Fixes

* **deps:** update rust crate http-body-util to v0.1.5 ([#108](https://github.com/jrjohn/arcana-cloud-rust/issues/108)) ([7db7ec4](https://github.com/jrjohn/arcana-cloud-rust/commit/7db7ec48c506df375eec80cee8ffc7556168de66))
* **deps:** update rust crate hyper to v1.11.1 ([#110](https://github.com/jrjohn/arcana-cloud-rust/issues/110)) ([e082dec](https://github.com/jrjohn/arcana-cloud-rust/commit/e082deccdad574deeba5242637e2cd89113a7340))

## [1.1.3](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.2...v1.1.3) (2026-09-19)


### Bug Fixes

* **deps:** update rust crate futures to v0.3.34 ([#107](https://github.com/jrjohn/arcana-cloud-rust/issues/107)) ([0866124](https://github.com/jrjohn/arcana-cloud-rust/commit/0866124ed793718a23ceeb749f0e66859c2cec6e))

## [1.1.2](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.1...v1.1.2) (2026-09-18)


### Bug Fixes

* **deps:** update rust crate deadpool-redis to v0.23.1 ([#105](https://github.com/jrjohn/arcana-cloud-rust/issues/105)) ([b32bde4](https://github.com/jrjohn/arcana-cloud-rust/commit/b32bde4244f407671f694d650ae9b091f7f57f9f))
* **deps:** update rust crate wasmtime to v48 ([#101](https://github.com/jrjohn/arcana-cloud-rust/issues/101)) ([d035b4b](https://github.com/jrjohn/arcana-cloud-rust/commit/d035b4b3530c14f1b1e4babe13bcf5e6a2a67bdd))

## [1.1.1](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.1.0...v1.1.1) (2026-09-16)


### Bug Fixes

* **deps:** update rust crate wasmtime-wasi to v48 ([#102](https://github.com/jrjohn/arcana-cloud-rust/issues/102)) ([dd5bc21](https://github.com/jrjohn/arcana-cloud-rust/commit/dd5bc21ad865d972a1815a46b3090ae91beb567a))

## [1.1.0](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.0.1...v1.1.0) (2026-09-03)


### Features

* **deploy:** 把 pod 真的切開 —— worker/scheduler 成為獨立角色 ([#99](https://github.com/jrjohn/arcana-cloud-rust/issues/99)) ([8fed441](https://github.com/jrjohn/arcana-cloud-rust/commit/8fed441fe9d2d133c7ab6f5d9f024de6547c28b1))

## [1.0.1](https://github.com/jrjohn/arcana-cloud-rust/compare/v1.0.0...v1.0.1) (2026-08-03)


### Bug Fixes

* **ci:** derive :1.0.0 from build-N image instead of exporting static tag ([3923b15](https://github.com/jrjohn/arcana-cloud-rust/commit/3923b157252364a93bd147783f14e3c166c1207e))
* **ci:** harden Coverage (llvm-cov) gate, drop DinD bind-mount + swallow ([e12589f](https://github.com/jrjohn/arcana-cloud-rust/commit/e12589f2ac40f6ca7f62166acf965b2250ed0f3d))
* **deps:** update rust crate reqwest to 0.13 ([#56](https://github.com/jrjohn/arcana-cloud-rust/issues/56)) ([925d609](https://github.com/jrjohn/arcana-cloud-rust/commit/925d6095c0670b96f74404cb47784de8cef0bf0d))
