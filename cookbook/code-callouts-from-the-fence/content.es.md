---
title: "Manual de operación de Relay"
subtitle: "El servicio de notificaciones en un solo servidor"
author: "Equipo de plataforma"
---

# Desplegar una versión {kicker="Capítulo 3" lead="El fichero de configuración, el script de despliegue y las comprobaciones posteriores, tal como se ejecutan en el servidor."}

Relay envía los correos y notificaciones push de la tienda. Se ejecuta como un único proceso detrás del balanceador y lee sus ajustes de un solo fichero JSON. Cada versión llega en un paquete tar del pipeline; desplegarla lleva un script y unos cuarenta segundos. Copie cualquier listado en una terminal o un editor y funcionará igual: los cuadrados numerados no forman parte del archivo.

## El fichero de configuración

El fichero está en `/etc/relay/config.json` y pertenece a `root`. El script lo copia en cada versión, así que los cambios se aplican al siguiente despliegue.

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
2. Sin contraseña en la URL: la base de datos valida el certificado del servidor.
3. Ocho conexiones bastan para cuatro workers y la capa web; no supere las doce.
4. Un worker por núcleo; cada uno compone un mensaje y lo entrega a una pasarela.
5. Espera 2, 4, 8 y 16 segundos entre intentos; tras el quinto, el mensaje se descarta.

:::paragraphs{style="resume"}
Los dos valores que más se ajustan son el pool :conum[3]{of="lst:config"} y el número de workers :conum[4]{of="lst:config"}. Cámbielos a la vez: cada worker retiene una conexión mientras compone, así que el pool debe ser al menos el doble que los workers.
:::

## El script de despliegue

El script recibe el número de versión como único argumento. Desempaqueta la versión nueva junto a la activa, actualiza un enlace simbólico y reinicia el servicio, de modo que una versión fallida se deshace devolviendo el enlace a la anterior.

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

1. Detiene el script si falla una orden, falta una variable o se rompe una tubería. Sin esta línea, una migración fallida reiniciaría igualmente el servicio.
2. El argumento es solo la versión, `2.4.1`, nunca el nombre del archivo comprimido.
3. Estas tres líneas preparan la versión sin tocar la activa: desempaquetan el paquete, copian la configuración y ejecutan las migraciones.
4. El cambio efectivo: `-n` sustituye el enlace en vez de crear otro dentro de la versión anterior.
5. Consulta el endpoint de salud hasta cinco veces. Si falla aquí, la versión ya está enlazada pero no responde: vuelva atrás.

:::paragraphs{style="resume"}
Si :conum[3]{of="lst:deploy"} falla, aún no ha cambiado nada: la versión anterior sigue enlazada y en marcha. Corrija la causa y lance de nuevo el script con la misma versión; sobrescribirá el directorio incompleto. Si falla :conum[5]{of="lst:deploy"}, la nueva versión está enlazada pero no responde: pase a la vuelta atrás del final del capítulo.
:::

## Comprobar la versión

Al terminar el script, dos órdenes confirman que la nueva versión está activa. La sesión siguiente muestra la salida de un despliegue limpio.

```console {#lst:check callouts="1,2,4,5-6" title="Terminal"}
$ sudo ./deploy.sh 2.4.1
$ systemctl show relay -p ActiveState -p ActiveEnterTimestamp
ActiveState=active
ActiveEnterTimestamp=Tue 2026-12-08 09:14:02 UTC
$ readlink /srv/relay/current
/srv/relay/releases/relay-2.4.1
```

1. Un despliegue limpio no imprime nada: `curl -fsS` calla cuando todo va bien.
2. Pide a `systemd` dos propiedades del servicio en lugar de todo su estado.
3. La hora debe coincidir con este despliegue; una anterior indica que no hubo reinicio.
4. El enlace apunta exactamente a la versión solicitada.

## Volver atrás

Para deshacer una versión, apunte el enlace a la anterior y reinicie el servicio. A propósito, ningún script automatiza este paso: se vuelve atrás cuando algo ya falla, y tres órdenes tecleadas se verifican mejor que un script que podría compartir el problema.

```console {#lst:rollback callouts="2,4,5" title="Terminal"}
$ cd /srv/relay
$ ls releases
relay-2.4.0  relay-2.4.1
$ sudo ln -sfn releases/relay-2.4.0 current
$ sudo systemctl restart relay
```

1. Las versiones conviven una junto a otra; la más reciente aparece al final de la lista.
2. El mismo cambio de enlace que en `deploy.sh`, una versión hacia atrás.
3. Al reiniciar se carga el binario antiguo con la configuración de su propio directorio.

:::paragraphs{style="resume"}
Las migraciones de la versión nueva permanecen en la base de datos: por eso toda migración de Relay debe ser compatible con la versión anterior. Compruébelo antes de fusionarla, nunca durante una vuelta atrás.
:::
