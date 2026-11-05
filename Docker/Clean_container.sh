DOCKER_BASE_DIR="/opt/ezf-backend"
RELEASE_DIR="target/release/"

TRASH_DIR="${DOCKER_BASE_DIR}/trash"
mkdir -p ${TRASH_DIR}

mv ./* ${TRASH_DIR}/

mv ${TRASH_DIR}/00-load_data.sh 00-load_data.sh
mv ${TRASH_DIR}/02-ezf-backend.sh 02-ezf-backend.sh
mv ${TRASH_DIR}/DTERMINAL DTERMINAL
mv ${TRASH_DIR}/DBACKEND_LAUNCHER DBACKEND_LAUNCHER
mv ${TRASH_DIR}/deployment deployment
mv ${TRASH_DIR}/${RELEASE_DIR}/BackendSrv BackendSrv
mv ${TRASH_DIR}/${RELEASE_DIR}/ezf-plugin-worker ezf-plugin-worker
mv ${TRASH_DIR}/Rocket.toml Rocket.toml
mv ${TRASH_DIR}/Cargo.toml Cargo.toml

mkdir -p ${DOCKER_BASE_DIR}/docs
mv ${TRASH_DIR}/docs/TestCases docs/TestCases
rm -rf ${TRASH_DIR}