# TRIAL, never merged (#7794): the build, the take-down and the film, in one job.
O=$FARM_DATA/$FARM_LANE; F=$O/${3:-down}; rm -rf "$F/asks" "$F/end" "$F/moves.jsonl"; mkdir -p "$F"
export BRAIN_MODE=fake V2_BIN=$O/engine/bin SOULS_REPLICA_PKG=$O/engine/lib V2_REPLICA_PKG=$O/engine/lib SIM_ASSETS_CACHE=$O/assets CADDY=$PWD/trial/front-door.mjs
exec node trial/n32-down.mjs --out "$F" --until "${1:-60}" ${2:+--leave}
