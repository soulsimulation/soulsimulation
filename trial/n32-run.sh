# TRIAL, never merged (#9142): the build and the film, in one job; `n32-ask` lays asks into the folder beside it.
O=$FARM_DATA/$FARM_LANE; F=$O/film; rm -rf "$F/asks" "$F/end"; mkdir -p "$F"
export BRAIN_MODE=fake V2_BIN=$O/engine/bin SOULS_REPLICA_PKG=$O/engine/lib V2_REPLICA_PKG=$O/engine/lib SIM_ASSETS_CACHE=$O/assets CADDY=$PWD/trial/front-door.mjs
exec node trial/film-two-floors.mjs --repo . --out "$F" --until "${1:-80}"
