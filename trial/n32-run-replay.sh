# TRIAL, never merged (#9142): n32-run-replay.sh <engine folder> <run folder> <asks folder> <out folder>, all under $FARM_DATA/$FARM_LANE
O=$FARM_DATA/$FARM_LANE; W=$(ls -d "$O/$2"/w-*/ | tail -1)
export BRAIN_MODE=fake V2_BIN=$O/$1/bin SOULS_REPLICA_PKG=$O/$1/lib V2_REPLICA_PKG=$O/$1/lib SIM_ASSETS_CACHE=$O/assets CADDY=$PWD/trial/front-door.mjs
exec node trial/n32-replay.mjs --world "$W" --asks "$O/$3" --out "$O/$4"
