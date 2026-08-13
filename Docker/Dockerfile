FROM rust:latest
EXPOSE 8081
ENV EZFBACKEND_HOME=/opt/ezf-backend
ENV EZFBACKEND_SWAGGERUI=1
ENV EZFBACKEND_LOGIN_REQUIRED=1
ENV EZFBACKEND_DOCKERIZED=1
ENV EZFBACKEND_SHAREDLIBS=so
RUN apt -y update && apt -y upgrade
RUN apt -y install tmux
RUN apt -y install vim && apt -y install less
RUN apt -y install unixodbc unixodbc-dev
RUN apt -y install libclang-dev
WORKDIR /opt/ezf-backend
COPY . .
RUN cp Config/config_dev.json Config/config.json
RUN cargo update
RUN /bin/sh run_make.sh
RUN /bin/sh Docker/Clean_container.sh
# CMD ["/bin/sh", "-c", "./DTERMINAL start && tail -f /dev/null"]
CMD ["tail", "-f",  "/dev/null"]

# Docker commands to build and run the container:
#--------------------------------------------------------------
#docker exec -it --user root ezf-backend bash
#docker build . -f Docker/dockerfile -t backend
#docker run -d -p 127.0.0.1:8081:8081 --expose 8081 --name ezf-backend backend