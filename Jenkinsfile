// Jenkinsfile — multibranch pipeline for arcana-cloud-rust
// Adapted from legacy rust-app-pipeline (single-branch job polling SCM).
//
// Key differences from the legacy XML-embedded script:
//   * `checkout scm` (no hardcoded branch=main)        — supports every branch + every PR
//   * `pollSCM` trigger removed                        — Jenkins multibranch + GitHub webhook drive triggers
//   * "Push to Registry" + "Arch Qube Metrics" gated   — only main pushes to registry; PR builds stay local
//   * SonarQube gets pullrequest.* params on PRs       — PR-decoration in Sonar UI
//   * `dir("${env.PROJECTS_DIR}/...")` blocks removed  — multibranch uses workspace root

pipeline {
    // agent none at the top: the executor is taken by the "Rust CI" wrapper stage below,
    // i.e. only AFTER lock('ci-heavy-build') is acquired, so a build waiting for the lock
    // holds no executor (same shape as android #83 / springboot #176).
    agent none

    options {
        // Serialize ALL rust builds (every branch + PR) on the shared CI host.
        // disableConcurrentBuilds() below is per-branch only. On 2026-09-24 rust PR-124,
        // PR-125 and main #534 compiled concurrently from 01:01-01:16 alongside a springboot
        // integration run; from ~02:20 the 23 GB host went into swap thrash (cron jobs
        // started but never finished, docker stopped answering, sshd could not even send
        // its banner) and stayed hung until a manual reboot at 10:24 — PR-124 "ran" 569 min
        // past its 180 min timeout because Jenkins itself was frozen. Android and springboot
        // were serialized for the same reason (ci-android-build / ci-springboot-build).
        // lock MUST stay BEFORE timeout: options nest in declaration order, so the timeout
        // starts only after the lock is acquired and lock-wait never counts toward it.
        // main goes before every PR of all repos that share this lock; equal priority: first come, first served
        lock(resource: 'ci-heavy-build', priority: env.BRANCH_NAME == 'main' ? 2 : 0)
        // Only a backstop for what the limit of the stage "Build" does not cover: the wait for an
        // executor (this build holds the lock meanwhile), the checkout and `post`.
        timeout(time: 12, unit: 'HOURS')
        buildDiscarder(logRotator(numToKeepStr: '20', artifactNumToKeepStr: '1'))
        // PR builds: a newer push aborts the older build (frees executors + locks; Renovate PRs stacked 5 builds 2026-12-09).
        // main / release branches: abortPrevious=false -> queue, never cut a release/sign/push midway.
        disableConcurrentBuilds(abortPrevious: env.CHANGE_ID != null)
        timestamps()
    }

    environment {
        APP_NAME  = "rust-app"
        REGISTRY  = "localhost:5000"
        IMAGE_TAG = "${REGISTRY}/arcana/${APP_NAME}"
        VERSION   = "1.0.0"
        COVERAGE_IMAGE_TAG = "${REGISTRY}/arcana/rust-coverage"
    }

    stages {
      stage("Rust CI") {
        // Single executor for the whole build, allocated inside the lock (top-level agent none).
        agent any
        stages {
        // The time limit is on this inner stage because a stage applies its options before it gets its
        // agent: next to `agent`, or in the options at the top, it also counts the wait for a free
        // executor. On 2026-12-28 a build spent two of its three hours waiting like that.
        stage("Build") {
        options { timeout(time: 180, unit: 'MINUTES') }
        stages {
        stage("Checkout") {
            steps {
                checkout scm
                sh 'git log -1 --oneline'
                script {
                    echo "Branch: ${env.BRANCH_NAME ?: 'unknown'}"
                    echo "PR: ${env.CHANGE_ID ?: 'no'} (target: ${env.CHANGE_TARGET ?: 'n/a'})"
                }
            }
        }

        stage("Cleanup Old Images") {
            // NOTE: the global `docker image prune -f` was REMOVED here — on the
            // shared host daemon it deleted images other concurrent builds were
            // mid-use of ("No such image" flakes). Disk hygiene is handled off-build
            // by the 03:00 cron /data/devops/scripts/docker-cleanup.sh. We still
            // rotate only THIS app's own build-N images (scoped, collision-free).
            steps {
                sh '''
                    # keep only the previous build image (layer cache); the
                    # registry holds every build-N tag durably
                    docker images --format '{{.Repository}}:{{.Tag}}' \
                        | grep -E "^${IMAGE_TAG}:build-[0-9]+$" \
                        | sed 's/.*:build-//' | sort -rn | tail -n +2 \
                        | sed "s|^|${IMAGE_TAG}:build-|" \
                        | xargs -r docker rmi 2>/dev/null || true
                    docker compose -f docker-compose.test.yml down \
                        --remove-orphans 2>/dev/null || true
                '''
            }
        }

        stage("Docker Compose Build") {
            // Build under the UNIQUE build-N name so buildkit's containerd image
            // store never re-exports a static shared tag. Exporting `:1.0.0` directly
            // fails with `image "...:1.0.0": already exists` when a prior build's
            // :1.0.0 lingers (Cleanup rotates only build-N) or when a concurrent
            // PR build exports the same static name on this shared host daemon.
            // `docker tag` then derives :1.0.0 from build-N — a metadata reassign
            // that always overwrites cleanly. Mirrors arcana-cloud-nodejs/springboot.
            steps {
                sh "CI_BUILD_IMAGE=${IMAGE_TAG}:build-${BUILD_NUMBER} docker compose -f docker-compose.ci.yml build"
                sh "docker tag ${IMAGE_TAG}:build-${BUILD_NUMBER} ${IMAGE_TAG}:${VERSION}"
                // Push build-N to the registry NOW, before the ~12min Unit-Tests +
                // Coverage window. build-N is otherwise local-only until "Push to
                // Registry" (which runs AFTER the integration stages), so the host
                // disk-GC / a sibling prune can evict the local tag mid-build and the
                // Layered gRPC `docker compose up` (and kind-smoke pull-fallback) then
                // die with `failed to resolve reference ...:build-N: not found`. An
                // early registry copy makes those consumers auto-pull instead. Verified
                // green on PR-15 #5; mirrors arcana-cloud-nodejs/springboot early-push.
                sh "docker push ${IMAGE_TAG}:build-${BUILD_NUMBER}"
            }
        }

        stage("Unit Tests") {
            // Blocking: a failing cargo test now fails the build. The inner `|| true`
            // was removed from docker-compose.test.yml's test command so the non-zero
            // cargo exit propagates out of `docker compose run`.
            steps {
                // Named (not --rm) so the clippy JSON the same container wrote can be
                // copied out for the SonarQube import; DinD makes compose bind mounts
                // resolve to a stray host path, which is why docker cp is used here too
                // (same reason as the coverage stage below).
                sh '''
                    set -e
                    T="arcana-rust-test-${BUILD_NUMBER}"
                    # Remove the container AND its /app volume on any exit, even when a step above
                    # fails under set -e (failed coverage runs left 20 GB volumes and filled /data, 2026-11-17).
                    # The MySQL and Redis that the tests start go too: they stayed up until the next build of the branch.
                    trap 'docker rm -fv "$T" >/dev/null 2>&1 || true; docker compose -f docker-compose.test.yml down -v --remove-orphans -t 1 || true' EXIT
                    # sh skips the EXIT trap when Jenkins stops the step (abort, timeout): make TERM a normal exit
                    trap 'exit 143' TERM INT HUP
                    docker rm -fv "$T" 2>/dev/null || true
                    docker compose -f docker-compose.test.yml build test
                    set +e
                    docker compose -f docker-compose.test.yml run --name "$T" test
                    RC=$?
                    set -e
                    rm -f clippy-report.json
                    docker cp "$T":/app/clippy-report.json ./clippy-report.json 2>/dev/null \
                        || echo "no clippy report produced"
                    docker rm -fv "$T" 2>/dev/null || true
                    [ -f clippy-report.json ] && echo "clippy report: $(wc -l < clippy-report.json) json lines"
                    exit $RC
                '''
            }
        }

        stage("Coverage (llvm-cov)") {
            // Blocking: a failing/missing cargo-llvm-cov run now fails the build.
            // DinD-safe: this Jenkins talks to the HOST daemon, so
            // docker-compose.coverage.yml's `- .:/app` bind mount resolved to a
            // stray host path (empty /app) — cargo-llvm-cov silently produced no
            // report, and the catchError + `|| true` swallowed that as green.
            // Instead build the toolchain image, then copy source IN via a tar
            // stream and the lcov report OUT with docker cp (same pattern as the
            // Architecture Qube stage below).
            //
            // Build under the UNIQUE build-N name (same fix as "Docker Compose
            // Build" above) so buildkit's containerd image store never re-exports
            // the static `:latest` tag — a prior build's `:latest` lingering in the
            // store (this stage has no Cleanup-style pruning) or a concurrent PR
            // build exporting the same static name both fail export with
            // `image "...:latest": already exists` (PR-104 build#1). Unlike
            // rust-app:1.0.0, no downstream stage or registry push consumes this
            // tag, so build-N is used directly with no `docker tag` step, and the
            // build-N image is removed at the end of the stage instead of relying
            // on "Cleanup Old Images" (which only rotates ${IMAGE_TAG}, not this
            // image) to avoid leaking local disk across builds.
            steps {
                sh "CI_COVERAGE_IMAGE=${COVERAGE_IMAGE_TAG}:build-${BUILD_NUMBER} docker compose -f docker-compose.coverage.yml build coverage"
                sh '''
                    set -e
                    COV="arcana-rust-coverage-${BUILD_NUMBER}"
                    # Remove the container AND its /app volume on any exit, even when a step above
                    # fails under set -e (failed coverage runs left 20 GB volumes and filled /data, 2026-11-17).
                    trap 'docker rm -fv "$COV" >/dev/null 2>&1 || true' EXIT
                    trap 'exit 143' TERM INT HUP
                    docker rm -fv "$COV" 2>/dev/null || true
                    # Same limit as docker-compose.coverage.yml: above it this container fails, not the host.
                    docker create --name "$COV" --memory 6g --memory-swap 6g -v /app -w /app \
                        "${COVERAGE_IMAGE_TAG}:build-${BUILD_NUMBER}" \
                        sh scripts/run-coverage.sh
                    tar --exclude=./.git --exclude=./target --exclude=./coverage \
                        --exclude=./arch-qube-reports --exclude=./.scannerwork \
                        -C . -cf - . \
                        | docker cp - "$COV":/app
                    # set +e: under set -e a failing run exited here, so `exit $COV_RC` below was dead
                    # code and the partial coverage report was never copied out.
                    set +e
                    docker start -a "$COV"
                    COV_RC=$?
                    set -e
                    mkdir -p coverage
                    docker cp "$COV":/app/coverage/. coverage/ 2>/dev/null || true
                    docker rm -fv "$COV" 2>/dev/null || true
                    docker rmi "${COVERAGE_IMAGE_TAG}:build-${BUILD_NUMBER}" 2>/dev/null || true
                    if [ -f coverage/lcov.info ]; then
                        sed -i "s|SF:/app/|SF:$(pwd)/|g" coverage/lcov.info
                        echo "Fixed LCOV paths: $(head -2 coverage/lcov.info)"
                        echo "Total SF entries: $(grep -c '^SF:' coverage/lcov.info)"
                    else
                        echo "coverage/lcov.info not found"
                    fi
                    exit $COV_RC
                '''
            }
        }

        stage("Integration: Layered gRPC") {
            // Serialize this repo's layered-compose stage: main + PR builds share
            // static compose project/network/container names and collide when concurrent.
            options { lock('ci-rust-layered') }
            // The stack is brought up in "Layered gRPC smoke", reused by "DAST (observe)",
            // and torn down in this parent stage's post { always } (runs whether either fails).
            stages {
            stage("Layered gRPC smoke") {
            // Blocking: a failing layered-gRPC smoke test now fails the build. The
            // teardown / network connect-disconnect lines keep their `|| true` (cleanup
            // must not fail); the gate is integration-smoke-test.sh's own exit code.
            steps {
                sh '''
                    JENKINS_ID=$(hostname)
                    CI_JWT_SECRET=placeholder GRPC_SHARED_SECRET=placeholder RUST_IMAGE=placeholder docker compose -p arcana-ci-rust-grpc \
                        -f deployment/layered/docker-compose-ci-grpc.yml \
                        down -v --remove-orphans 2>/dev/null || true
                    # Reclaim the host bridge address pool before `up` creates
                    # arcana-ci-rust-net. The default pool has only ~30 /16 slots;
                    # closed-PR / finished-build `*_default` networks across all repos
                    # on this shared daemon are never reclaimed by our own project's
                    # `down`, so the pool exhausts and `up` dies with "all predefined
                    # address pools have been fully subnetted" (build #69). prune -f
                    # only removes container-less networks, so live builds are safe.
                    # Mirrors the android pipeline fix for the same error.
                    docker network prune -f >/dev/null 2>&1 || true
                    # Inter-layer gRPC shared secret and token signing secret: random per run, never committed.
                    export GRPC_SHARED_SECRET=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \\n')
                    export CI_JWT_SECRET=$(head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \\n')
                    RUST_IMAGE=${IMAGE_TAG}:build-${BUILD_NUMBER} \
                    docker compose -p arcana-ci-rust-grpc \
                        -f deployment/layered/docker-compose-ci-grpc.yml up -d
                    docker network connect arcana-ci-rust-net $JENKINS_ID 2>/dev/null || true
                    bash scripts/integration-smoke-test.sh \
                        http://arcana-ci-rust-controller:8080 grpc-layered 240
                    docker network disconnect arcana-ci-rust-net $JENKINS_ID 2>/dev/null || true
                '''
            }
            }
            stage("DAST (observe)") {
            // OBSERVE MODE: OWASP ZAP + safe-qube cross-account (IDOR) checks from
            // .safe-qube-authz.yaml against the live layered stack. Never fails the build:
            // any failure marks only this stage UNSTABLE. ZAP baseline (passive), not
            // api-scan: the layered controller router (create_router_legacy) does not
            // serve /api-docs/openapi.json. ZAP only ever targets this throwaway CI stack.
            // DinD: no workspace bind mounts — docker create + docker cp only.
            steps {
                catchError(buildResult: 'SUCCESS', stageResult: 'UNSTABLE') {
                withCredentials([usernamePassword(credentialsId: 'github-credentials', usernameVariable: 'SQ_GH_USER', passwordVariable: 'GITHUB_TOKEN')]) {
                    sh '''#!/bin/bash
                        set -euo pipefail
                        SFX=$(printf '%s' "${BRANCH_NAME}-${BUILD_NUMBER}" | tr -c 'A-Za-z0-9_.-' '-')
                        ZAP="arcana-dast-zap-$SFX"; SQ="arcana-dast-sq-$SFX"
                        trap 'docker rm -fv "$ZAP" "$SQ" >/dev/null 2>&1 || true' EXIT
                        trap 'exit 143' TERM INT HUP
                        docker rm -fv "$ZAP" "$SQ" >/dev/null 2>&1 || true
                        NET=arcana-ci-rust-net
                        TARGET=http://arcana-ci-rust-controller:8080
                        ZAP_IMG=zaproxy/zap-stable:2.16.1
                        SQ_IMG="arcana.boo/arcana/safe-qube:$(tr -d '[:space:]' < tools/safe-qube-dast.version)"
                        docker image inspect "$SQ_IMG" >/dev/null 2>&1 || docker pull -q "$SQ_IMG" >/dev/null
                        rm -rf safe-qube-dast-reports && mkdir -p safe-qube-dast-reports
                        docker create --name "$ZAP" --network "$NET" -v /zap/wrk "$ZAP_IMG" \
                            zap-baseline.py -t "$TARGET" -J zap.json -I >/dev/null
                        docker run --rm -u 0 --volumes-from "$ZAP" --entrypoint chown "$ZAP_IMG" zap:zap /zap/wrk
                        docker start -a "$ZAP" || true
                        docker cp "$ZAP":/zap/wrk/zap.json safe-qube-dast-reports/zap.json
                        docker create --name "$SQ" --network "$NET" -v /src -v /output "$SQ_IMG" \
                            dast --target "$TARGET" --src /src --zap-report /src/zap.json --ci \
                            --format json,markdown,sarif,pr-comment -o /output >/dev/null
                        docker cp .safe-qube-authz.yaml "$SQ":/src/.safe-qube-authz.yaml
                        docker cp safe-qube-dast-reports/zap.json "$SQ":/src/zap.json
                        set +e
                        docker start -a "$SQ"
                        SQ_RC=$?
                        set -e
                        docker cp "$SQ":/output/. safe-qube-dast-reports/ 2>/dev/null || true
                        if [ -n "${CHANGE_ID:-}" ]; then
                            SQ_REPO=$(printf '%s' "${CHANGE_URL:-}" | sed -E 's#https://github.com/([^/]+/[^/]+)/pull/.*#\\1#')
                            docker run --rm -e GITHUB_TOKEN --volumes-from "$SQ" "$SQ_IMG" \
                                pr-comment /output/safe-qube-pr-comment.md --repo "$SQ_REPO" --pr "$CHANGE_ID" || true
                        fi
                        exit $SQ_RC
                    '''
                }
                }
            }
            post {
                always {
                    archiveArtifacts artifacts: 'safe-qube-dast-reports/**', allowEmptyArchive: true
                }
            }
            }
            }
            post {
                always {
                    sh '''
                        docker network disconnect arcana-ci-rust-net $(hostname) 2>/dev/null || true
                        CI_JWT_SECRET=placeholder GRPC_SHARED_SECRET=placeholder RUST_IMAGE=placeholder docker compose -p arcana-ci-rust-grpc \
                            -f deployment/layered/docker-compose-ci-grpc.yml \
                            down -v --remove-orphans 2>/dev/null || true
                    '''
                }
            }
        }

        stage("Integration: K8s gRPC") {
            // Serialize ALL kind/k8s stages host-wide: concurrent kind clusters
            // OOM-killed image imports on the 24G shared host (exit 137).
            options { lock('ci-kind-global') }
            // Blocking: a failing kind/k8s gRPC smoke test now fails the build.
            steps {
                sh '''#!/bin/bash
                    export PATH="/var/jenkins_home/bin:${PATH}"
                    kind version || { echo "kind not found"; exit 1; }
                    bash scripts/kind-smoke-test.sh "${IMAGE_TAG}:build-${BUILD_NUMBER}" grpc 480
                '''
            }
            post {
                always {
                    sh '''#!/bin/bash
                        export PATH="/var/jenkins_home/bin:${PATH}"
                        kind get clusters 2>/dev/null | grep arcana-ci | while read cl; do
                          kind delete cluster --name "$cl" 2>/dev/null || true
                        done
                    '''
                }
            }
        }

        stage("SonarQube Analysis") {
            // Blocking quality gate. NO sonar.pullrequest.* params: this is SonarQube
            // Community Build, which rejects them ("Developer Edition or above is
            // required") and fails the scan. Analyze every branch/PR with the plain
            // project key. waitForQualityGate() needs a server->Jenkins webhook (not
            // configured here), so poll the compute-engine task named in
            // .scannerwork/report-task.txt, then read the gate status; exit 1 if not OK.
            // The jenkins agent has only curl (no jq), so parse JSON with grep.
            steps {
                withSonarQubeEnv('SonarQube') {
                    sh """sonar-scanner \
                      -Dsonar.projectKey=rust-app \
                      -Dsonar.projectName="Rust App" \
                      -Dsonar.sources=crates \
                      -Dsonar.exclusions=target/**,**/target/**,**/*.proto \
                      -Dsonar.rust.clippy.enabled=false \
                      -Dsonar.rust.clippyReport.reportPaths=clippy-report.json \
                      -Dsonar.scm.disabled=true \
                      -Dsonar.rust.lcov.reportPaths=coverage/lcov.info"""
                    sh '''
                        set -e
                        # Not in the log, and to curl through stdin: arguments are visible to other processes.
                        set +x
                        TOKEN="${SONAR_AUTH_TOKEN:-$SONAR_TOKEN}"
                        RT=.scannerwork/report-task.txt
                        [ -f "$RT" ] || { echo "report-task.txt not found — scanner did not run"; exit 1; }
                        CE_TASK_ID=$(grep '^ceTaskId=' "$RT" | cut -d= -f2-)
                        echo "CE task id: $CE_TASK_ID"
                        ANALYSIS_ID=""
                        for i in $(seq 1 60); do
                            RESP=$(printf 'user = "%s:"\\n' "$TOKEN" | curl -s -K - "$SONAR_HOST_URL/api/ce/task?id=$CE_TASK_ID")
                            ST=$(echo "$RESP" | grep -o '"status":"[A-Z_]*"' | head -1 | cut -d'"' -f4)
                            echo "  CE status: ${ST:-?} (try $i)"
                            if [ "$ST" = "SUCCESS" ]; then
                                ANALYSIS_ID=$(echo "$RESP" | grep -o '"analysisId":"[^"]*"' | head -1 | cut -d'"' -f4)
                                break
                            elif [ "$ST" = "FAILED" ] || [ "$ST" = "CANCELED" ]; then
                                echo "CE task ended $ST"; exit 1
                            fi
                            sleep 5
                        done
                        [ -n "$ANALYSIS_ID" ] || { echo "CE task did not finish in time"; exit 1; }
                        GATE=$(printf 'user = "%s:"\\n' "$TOKEN" | curl -s -K - "$SONAR_HOST_URL/api/qualitygates/project_status?analysisId=$ANALYSIS_ID")
                        GST=$(echo "$GATE" | grep -o '"status":"[A-Z]*"' | head -1 | cut -d'"' -f4)
                        echo "Quality gate: ${GST:-UNKNOWN}"
                        if [ "$GST" != "OK" ]; then
                            echo "--- gate response ---"; echo "$GATE"
                            exit 1
                        fi
                    '''
                }
            }
        }

        stage("Safe Qube") {
            // safe-qube (jrjohn/arcana-safe-qube): secrets, dependency CVEs, container/IaC config and
            // Arcana rules. BLOCKING MODE (P3): critical = build fails; below threshold only = UNSTABLE;
            // the report is archived either way. Same DinD-safe shape as Architecture Qube below.
            steps {
                withCredentials([usernamePassword(credentialsId: 'github-credentials', usernameVariable: 'SQ_GH_USER', passwordVariable: 'GITHUB_TOKEN')]) {
                script {
                    def sqRc = sh(returnStatus: true, script: """
                        SQ="arcana-safe-qube-\$(printf '%s' "\${BRANCH_NAME}-\${BUILD_NUMBER}" | tr -c 'A-Za-z0-9_.-' '-')"
                        trap 'docker rm -fv "\$SQ" >/dev/null 2>&1 || true' EXIT
                        trap 'exit 143' TERM INT HUP
                        docker rm -fv "\$SQ" 2>/dev/null || true
                        # Pinned in tools/safe-qube.version; NO :latest fallback (an unpinned image would
                        # change the verdict without a commit here).
                        SQ_IMG="arcana.boo/arcana/safe-qube:\$(tr -d '[:space:]' < tools/safe-qube.version)"
                        docker image inspect "\$SQ_IMG" >/dev/null 2>&1 || docker pull -q "\$SQ_IMG" >/dev/null \\
                            || { echo "\$SQ_IMG not pullable — NOT a pass"; exit 1; }
                        docker create --name "\$SQ" -v /src -v /output "\$SQ_IMG" \\
                            scan /src --framework cloud-rust --ci --format json,markdown,sarif,pr-comment -o /output >/dev/null
                        tar --exclude=./.git --exclude=./target --exclude=./node_modules --exclude=./build \\
                            --exclude=./.gradle --exclude=./coverage --exclude=./.scannerwork \\
                            --exclude=./arch-qube-reports --exclude=./safe-qube-reports \\
                            -C . -cf - . | docker cp - "\$SQ":/src
                        set +e
                        docker start -a "\$SQ"
                        SQ_RC=\$?
                        set -e
                        mkdir -p safe-qube-reports
                        docker cp "\$SQ":/output/. safe-qube-reports/ 2>/dev/null || true
                        # PR builds: one summary comment on the PR (edited on each build). Token via env NAME only.
                        if [ -n "\${CHANGE_ID:-}" ]; then
                            SQ_REPO=\$(printf '%s' "\${CHANGE_URL:-}" | sed -E 's#https://github.com/([^/]+/[^/]+)/pull/.*#\\1#')
                            docker run --rm -e GITHUB_TOKEN --volumes-from "\$SQ" "\$SQ_IMG" \\
                                pr-comment /output/safe-qube-pr-comment.md --repo "\$SQ_REPO" --pr "\$CHANGE_ID" || true
                        fi
                        exit \$SQ_RC
                    """)
                    archiveArtifacts artifacts: 'safe-qube-reports/**', allowEmptyArchive: true
                    // BLOCKING (P3): a critical finding, or a scan that could not run, fails the build;
                    // below threshold without a critical is a warning (UNSTABLE). Exit codes: safe-qube 0.6.0.
                    if (sqRc == 3) {
                        // stage-only warning: a build marked UNSTABLE is reported to GitHub as a FAILED check
                        catchError(buildResult: 'SUCCESS', stageResult: 'UNSTABLE') {
                            error('safe-qube: below threshold (no critical) — see safe-qube-reports')
                        }
                    } else if (sqRc != 0) {
                        error("safe-qube: critical finding or scan failure (exit ${sqRc}) — see safe-qube-reports")
                    }
                }
                }
            }
        }

        stage("Architecture Qube") {
            // Blocking: arch-qube exits non-zero if the architecture score is below
            // --threshold 90. DinD-safe: this Jenkins talks to the HOST daemon, so a
            // `-v $(pwd):/project` bind mount resolves to a stray host path and scans an
            // empty tree (which is why the old `|| true` gate was fake). Instead copy the
            // source IN via a tar stream and the report OUT with docker cp, both through
            // anonymous volumes (/src, /output) that exist for the container.
            steps {
                sh '''
                    # Branch in the name: BUILD_NUMBER restarts at 1 on every branch, so two branches building
                    # at once used the same name and one's `docker rm -f` deleted the other's container.
                    AQ="arcana-arch-qube-$(printf '%s' "${BRANCH_NAME}-${BUILD_NUMBER}" | tr -c 'A-Za-z0-9_.-' '-')"
                    # Remove the container AND its /app volume on any exit, even when a step above
                    # fails under set -e (failed coverage runs left 20 GB volumes and filled /data, 2026-11-17).
                    trap 'docker rm -fv "$AQ" >/dev/null 2>&1 || true' EXIT
                    trap 'exit 143' TERM INT HUP
                    docker rm -fv "$AQ" 2>/dev/null || true
                    # Version pinned in tools/arch-qube.version (shared with tools/arch-check.sh).
                    # ghcr.io first (public, multi-arch), then arcana.boo. NO :latest fallback:
                    # an unpinned image changes the verdict without a commit in this repo.
                    AQ_VER="$(tr -d '[:space:]' < tools/arch-qube.version)"
                    AQ_IMG=""
                    for c in "ghcr.io/jrjohn/arch-qube:$AQ_VER" "arcana.boo/arcana/arch-qube:$AQ_VER"; do
                        if docker image inspect "$c" >/dev/null 2>&1 || docker pull -q "$c" >/dev/null 2>&1; then AQ_IMG="$c"; break; fi
                    done
                    [ -n "$AQ_IMG" ] || { echo "arch-qube $AQ_VER image not pullable from ghcr.io or arcana.boo — NOT a pass"; exit 1; }
                    docker create --name "$AQ" --network devops_default \
                        -v /src -v /output \
                        "$AQ_IMG" \
                        scan /src --framework rust --no-ai --ci \
                        --format json,markdown -o /output --threshold 90 || exit 1
                    tar --exclude=./.git --exclude=./target --exclude=./.scannerwork \
                        --exclude=./coverage --exclude=./arch-qube-reports \
                        -C . -cf - . \
                        | docker cp - "$AQ":/src || exit 1
                    # Jenkins runs sh with -e: without set +e a failing scan aborts here and the
                    # report that says WHY is never copied out.
                    set +e
                    docker start -a "$AQ"
                    AQ_RC=$?
                    set -e
                    mkdir -p arch-qube-reports
                    docker cp "$AQ":/output/. arch-qube-reports/ 2>/dev/null || true
                    docker rm -fv "$AQ" 2>/dev/null || true
                    exit $AQ_RC
                '''
            }
        }

        stage("Image Info") {
            steps {
                sh "docker images --format 'table {{.Repository}}:{{.Tag}}\\t{{.Size}}' | grep ${APP_NAME} || true"
            }
        }

        stage("Push to Registry") {
            when { branch 'main' }
            steps {
                // build-N was already pushed to the registry in "Docker Compose
                // Build" (early-push, see L80) and is durable there. Re-pushing it
                // here is redundant AND fragile: it is the only step that needs the
                // LOCAL :build-N tag, which a concurrent build's post-success
                // self-clean (shared IMAGE_TAG namespace) or host disk-GC can evict
                // mid-run -> `tag does not exist`. Only the :1.0.0 release tag still
                // needs publishing after the gates pass.
                sh "docker push ${IMAGE_TAG}:${VERSION}"
            }
        }

        // Supply chain: sign what was just pushed, BY DIGEST (a tag can be re-pointed;
        // a digest cannot), then verify immediately. Key-pair cosign, no Rekor upload
        // (private registry, offline verify). Signature lands in the same registry as a
        // single-manifest `sha256-<digest>.sig` tag, so --provenance=false and the
        // registry GC are unaffected. Observe mode: missing credentials -> UNSTABLE, never
        // a silent green. See docs/image-signing.md.
        stage("Sign Image") {
            when { branch 'main' }
            environment {
                COSIGN_IMAGE = "gcr.io/projectsigstore/cosign:v2.4.1@sha256:b03690aa52bfe94054187142fba24dc54137650682810633901767d8a3e15b31"
            }
            steps {
                script {
                    try {
                        withCredentials([
                            file(credentialsId: 'cosign-private-key', variable: 'COSIGN_KEY_FILE'),
                            string(credentialsId: 'cosign-password', variable: 'COSIGN_PASSWORD')
                        ]) {
                            sh '''
                                set -eu
                                REF=$(docker inspect --format '{{range .RepoDigests}}{{println .}}{{end}}' "${IMAGE_TAG}:${VERSION}" | grep "^${IMAGE_TAG}@sha256:" | head -1 || true)
                                [ -n "$REF" ] || { echo "no registry digest for ${IMAGE_TAG}:${VERSION}"; exit 1; }
                                echo "signing $REF"
                                # cosign image is distroless (no shell) and this DinD agent has no
                                # workspace bind mounts: ship the key in as a tar via docker cp.
                                KD=$(mktemp -d); C=; trap 'rm -rf "$KD"; [ -z "$C" ] || docker rm -fv "$C" >/dev/null 2>&1 || true' EXIT
                                trap 'exit 143' TERM INT HUP
                                mkdir "$KD/k"; cp "$COSIGN_KEY_FILE" "$KD/k/cosign.key"; chmod 755 "$KD/k"; chmod 644 "$KD/k/cosign.key"
                                cosign() {
                                    C=$(docker create --network host -e COSIGN_PASSWORD "$COSIGN_IMAGE" "$@")
                                    rc=0
                                    { tar --no-xattrs -C "$KD" -cf - k | docker cp - "$C":/; } || rc=$?
                                    [ $rc -ne 0 ] || docker start -a "$C" || rc=$?
                                    docker rm -f "$C" >/dev/null 2>&1 || true
                                    return $rc
                                }
                                cp deployment/cosign.pub "$KD/k/cosign.pub"; chmod 644 "$KD/k/cosign.pub"
                                cosign sign --yes --tlog-upload=false --key /k/cosign.key "$REF"
                                # hard gate: must verify with the COMMITTED deployment/cosign.pub,
                                # not a key derived from the private key we just signed with
                                cosign verify --insecure-ignore-tlog=true --key /k/cosign.pub "$REF" >/dev/null \
                                    || { echo "SIGNATURE GATE FAILED: $REF does not verify against deployment/cosign.pub"; exit 1; }
                                echo "verified signature on $REF against deployment/cosign.pub"
                            '''
                        }
                    } catch (org.jenkinsci.plugins.credentialsbinding.impl.CredentialNotFoundException e) {
                        unstable("image NOT signed: Jenkins credentials cosign-private-key / cosign-password missing (observe mode) - see docs/image-signing.md")
                    }
                }
            }
        }

        stage("Arch Qube Metrics") {
            when { branch 'main' }
            steps {
                catchError(buildResult: 'SUCCESS', stageResult: 'SUCCESS') {
                    sh "bash /data/projects/_scripts/arch-qube-metrics.sh \$(pwd) arcana-cloud-rust || true"
                }
            }
        }
        }
        }
        }
      // post runs on the stage's executor (its sh steps need a node; top-level has none)
      post {
          success {
              echo "Pipeline SUCCESS - ${APP_NAME}:${VERSION} branch=${env.BRANCH_NAME ?: '?'} pr=${env.CHANGE_ID ?: 'no'}"
              sh '''
                  # self-clean: keep only THIS build's image locally; previous
                  # build-N tags stay pullable from the registry
                  docker images --format '{{.Repository}}:{{.Tag}}' \
                      | grep -E "^${IMAGE_TAG}:build-[0-9]+$" \
                      | grep -v ":build-${BUILD_NUMBER}$" \
                      | xargs -r docker rmi 2>/dev/null || true
              '''
          }
          failure { echo "Pipeline FAILED - branch=${env.BRANCH_NAME ?: '?'} pr=${env.CHANGE_ID ?: 'no'}" }
          always  {
              echo "Build number ${BUILD_NUMBER} done"
              script {
                  if (env.BRANCH_NAME != 'main') {
                      // Every non-main build (PRs AND plain branch builds): drop the compose-built
                      // images named after this workspace (<workspace>-<service>:latest, 4.5-6 GB
                      // each). Nothing reuses them afterwards; left behind they filled /data to
                      // 96% then 98% (2026-11-18, the second time from branch builds, which have no
                      // CHANGE_ID). main keeps its own so the next main build reuses the layers.
                      sh '''
                          # compose names the project after the dir: lowercased, leading non-alnum dropped
                          # (long branch names give Jenkins dirs like "_pipeline-mb_ci_x").
                          P=$(basename "$PWD" | tr '[:upper:]' '[:lower:]' | sed 's/^[^a-z0-9]*//')
                          docker images --format '{{.Repository}}:{{.Tag}}' \
                              | grep -E "^${P}-[a-z0-9_-]+:" \
                              | xargs -r docker rmi 2>/dev/null || true
                      '''
                  }
              }
          }
      }
      }
    }
}
