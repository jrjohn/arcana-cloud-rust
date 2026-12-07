# 映像簽章(cosign)

main 推上 registry 的映像,在 `Sign Image` 階段**以 digest** 用 cosign 金鑰對簽章,簽完立刻驗證。
簽章以 `sha256-<digest>.sig` tag 存在同一個 registry(單一 manifest,不影響 `--provenance=false` 與 registry GC)。
不上傳 Rekor 公開透明紀錄(私有 registry,離線驗證)。

**觀察模式**:Jenkins 沒有下面兩個憑證時,階段標成 UNSTABLE(不是靜默綠燈),建置不擋。

cosign 映像釘在 `gcr.io/projectsigstore/cosign:v2.4.1@sha256:b03690aa…`。

## 1. 產生金鑰對(在自己電腦上,不要在 bluesea)

```bash
mkdir -p ~/cosign && cd ~/cosign
read -rs COSIGN_PASSWORD && export COSIGN_PASSWORD   # 輸入一組強密碼
docker run --rm -e COSIGN_PASSWORD -v "$PWD":/w -w /w \
  gcr.io/projectsigstore/cosign:v2.4.1 generate-key-pair
# 產出 cosign.key(私鑰,加密)與 cosign.pub(公鑰)
```

私鑰與密碼存進密碼管理器;**不要進 git**。`cosign.pub` 可以公開。

## 2. Jenkins 憑證(全域)

| ID | 類型 | 內容 |
|---|---|---|
| `cosign-private-key` | Secret file | `cosign.key` |
| `cosign-password` | Secret text | 產生金鑰時的密碼 |

加完後下一次 main 建置的 `Sign Image` 就會變綠並印出 `verified signature on …`。

## 3. 部署端驗證

```bash
docker run --rm -v "$PWD/cosign.pub":/cosign.pub:ro gcr.io/projectsigstore/cosign:v2.4.1 \
  verify --insecure-ignore-tlog=true --key /cosign.pub arcana.boo/arcana/rust-app@sha256:<digest>
```

退出碼 0 = 這個 digest 是我們 CI 簽的;非 0(`no signatures found` / `invalid signature`)= 拒絕部署。
請一律用 digest 驗證與部署,tag 可以被改指。
