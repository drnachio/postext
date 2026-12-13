---
title: "Manual de operación de Relay"
subtitle: "El servicio de notificaciones en un solo servidor"
author: "Equipo de plataforma"
---

# Desplegar una versión {kicker="Capítulo 3" lead="El fichero de configuración, el script de despliegue y las comprobaciones, tal como están en el servidor."}

Relay envía los correos y las notificaciones push de la tienda. Corre como un único proceso en un servidor, detrás del balanceador, y lee su configuración de un solo fichero JSON. Cada versión es un tarball que genera el pipeline; ponerla en marcha lleva un script y unos cuarenta segundos. Cualquier listado de este capítulo funciona copiado en una terminal o un editor: los cuadrados numerados no forman parte de los ficheros.

## El fichero de configuración

El fichero está en `/etc/relay/config.json` y pertenece a root. El script de despliegue lo copia en cada versión, así que un cambio en el fichero entra en vigor en el siguiente despliegue, no antes.

```json {#lst:config callouts="3,5,6,10,11" title="/etc/relay/config.json"}
{
  "service": "relay",
  "listen": "127.0.0.1:8080",
  "database": {
    "url": "postgres://relay@db1.internal/relay",
    "pool": 8,
    "timeoutMs": 5000
  },
  "queue": {
    "workers": 4,
    "retry": { "attempts": 5, "backoffMs": 2000 }
  },
  "logLevel": "info"
}
```

1. Solo loopback: el balanceador llega a Relay a través del proxy local.
2. Sin contraseña en la dirección: la base de datos confía en el certificado del servidor.
3. Ocho conexiones bastan para cuatro workers y la parte web; no pase de doce.
4. Un worker por núcleo; cada uno compone un mensaje y lo pasa a una pasarela.
5. Espera 2, 4 y 8 segundos entre intentos; tras el quinto, el mensaje se descarta.

:::paragraphs{style="resume"}
Los dos valores que más se tocan son el pool :conum[3]{of="lst:config"} y el número de workers :conum[4]{of="lst:config"}. Cámbielos a la vez: cada worker ocupa una conexión mientras compone, así que el pool debe ser al menos el doble que los workers.
:::

## El script de despliegue

El script recibe el número de versión como único argumento. Desempaqueta la versión junto a la que está en marcha, cambia un enlace simbólico y reinicia el servicio, de modo que una versión fallida se deshace apuntando el enlace hacia atrás.

```bash {#lst:deploy callouts="2,4,7-9,11,13" title="deploy.sh"}
#!/usr/bin/env bash
set -euo pipefail

RELEASE="relay-$1"
TARGET=/srv/relay/releases/$RELEASE

tar -xzf "dist/$RELEASE.tar.gz" -C /srv/relay/releases
cp /etc/relay/config.json "$TARGET/config.json"
"$TARGET/bin/relay" migrate "$TARGET/config.json"

ln -sfn "$TARGET" /srv/relay/current
systemctl restart relay
curl -fsS --retry 5 http://127.0.0.1:8080/health
```

1. Se detiene ante una orden que falla, una variable sin definir o un fallo en una tubería. Sin ella, una migración fallida reiniciaría igualmente el servicio.
2. El argumento es la versión, `2.4.1`, nunca el nombre del fichero.
3. Estas tres líneas preparan la versión sin tocar la que está en marcha: la desempaquetan, le copian la configuración y ejecutan sus migraciones.
4. El cambio en sí. `-n` sustituye el enlace en vez de crear otro dentro de la versión anterior.
5. Pregunta al punto de salud hasta cinco veces. Si aquí sale con error, la versión está enlazada pero no responde: vuelva atrás.

:::paragraphs{style="resume"}
Si :conum[3]{of="lst:deploy"} falla, aún no ha cambiado nada: la versión anterior sigue enlazada y en marcha. Corrija la causa y lance el script otra vez con la misma versión. Si falla :conum[5]{of="lst:deploy"}, la versión nueva está enlazada pero no sana: pase a la vuelta atrás del final del capítulo.
:::

## Comprobar la versión

Cuando el script termina, dos órdenes confirman que corre la versión correcta. La sesión de abajo es lo que imprime un despliegue correcto.

```console {#lst:check callouts="1,2,4,5-6" title="Terminal"}
$ sudo ./deploy.sh 2.4.1
$ systemctl show relay -p ActiveState -p ActiveEnterTimestamp
ActiveState=active
ActiveEnterTimestamp=Tue 2026-12-08 09:14:02 UTC
$ readlink /srv/relay/current
/srv/relay/releases/relay-2.4.1
```

1. Un despliegue correcto no imprime nada, porque `curl -fsS` calla cuando todo va bien.
2. Pide a systemd dos propiedades del servicio en lugar de todo su estado.
3. La hora debe ser la de este despliegue. Una hora anterior indica que no hubo reinicio.
4. El enlace nombra la versión que se pidió.

## Volver atrás

Para deshacer una versión, apunte el enlace a la anterior y reinicie el servicio. Ningún script lo hace, a propósito: se vuelve atrás cuando algo ya va mal, y tres órdenes tecleadas se siguen mejor que un script que puede compartir el fallo.

```console {#lst:rollback callouts="2,4,5" title="Terminal"}
$ cd /srv/relay
$ ls releases
relay-2.4.0  relay-2.4.1
$ sudo ln -sfn releases/relay-2.4.0 current
$ sudo systemctl restart relay
```

1. Las versiones se guardan una junto a otra; la más nueva es la última de la lista.
2. El mismo cambio que en el script de despliegue, una versión hacia atrás.
3. Al reiniciar se carga el código antiguo con la configuración de su directorio.

:::paragraphs{style="resume"}
Las migraciones de la versión nueva se quedan en la base de datos: cada migración de Relay debe funcionar con la versión anterior. Compruébelo antes de fusionarla.
:::
