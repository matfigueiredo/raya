# The landing page. Installers, updates and voice models are not in the repository:
# compose.yml mounts them from the server.
FROM nginx:1.27-alpine
COPY deploy/nginx.conf /etc/nginx/conf.d/default.conf
COPY index.html privacy.html code-signing.html install.sh /usr/share/nginx/html/
COPY assets /usr/share/nginx/html/assets
RUN chmod -R a+rX /usr/share/nginx/html
