FROM rust:latest
EXPOSE 8081
ENV EZFBACKEND_HOME=/opt/ezf-backend
ENV EZFBACKEND_SWAGGERUI=1
ENV EZFBACKEND_SHAREDLIBS=so
ENV EZF_PLUGIN_EXECUTOR=in_process
ENV EZF_PLUGIN_ALLOW_UNCONFINED=1
ENV EZFBACKEND_REFRESH_SKEW_SECONDS=3600
RUN apt -y update && apt -y upgrade
RUN apt -y install tmux
RUN apt -y install vim && apt -y install less
RUN apt -y install unixodbc unixodbc-dev
RUN apt -y install libclang-dev
WORKDIR /opt/ezf-backend
COPY . .
RUN cp Config/config_dev.json Config/config.json
# Cargo reuses the reviewed root Cargo.lock when present. If absent, the build creates it
# after run_make.sh has initialized the nested SDK and plugin submodules.
RUN cargo update
RUN /bin/sh run_make.sh
RUN /bin/sh Docker/Clean_container.sh
CMD ["tail", "-f",  "/dev/null"]

# Docker commands to build and run the container:
#--------------------------------------------------------------
#docker exec -it --user root ezf-backend bash
#docker build . -f Docker/dockerfile -t backend
#docker run -d -p 127.0.0.1:8081:8081 --expose 8081 --name ezf-backend backend