# Page d'accueil de xendev.eu : un fichier HTML statique servi par nginx (aucune dépendance, aucun cookie, aucune requête externe).
FROM nginx:1.27-alpine
COPY nginx.conf /etc/nginx/conf.d/default.conf
COPY index.html /usr/share/nginx/html/index.html
COPY img /usr/share/nginx/html/img
# Fichiers de référencement : robots.txt, sitemap.xml et llms.txt (résumé pour les IA), servis à la racine.
COPY robots.txt sitemap.xml llms.txt /usr/share/nginx/html/
HEALTHCHECK --interval=30s --timeout=3s CMD wget -q -O /dev/null http://127.0.0.1/ || exit 1
