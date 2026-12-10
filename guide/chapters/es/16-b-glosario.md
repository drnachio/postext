# Glosario esencial {style="glossary" summary="Términos clave de tipografía editorial y del motor Postext"}

**Afinidad (*affinity*).** Valor (`upstream` o `downstream`) que resuelve en qué extremo visual cae un cursor cuando un índice UTF-16 coincide con un salto automático o un cambio de dirección bidireccional.

**Ancla de texto.** Objeto JSON (`TextAnchor`) con el rango UTF-16, el texto y hasta 32 caracteres de contexto por lado para reencontrar marcas tras revisiones.

**Árbol Virtual del Documento (VDT).** Representación intermedia e inmutable de un libro maquetado, con coordenadas exactas para cada línea, glifo y figura. Todas las salidas leen el mismo VDT.

**Banda de apertura.** Franja superior declarativa que abre cada capítulo con número, epígrafe, título y entradilla a sangre en el color de la parte.

**Barniz selectivo (*varnish*).** Acabado de imprenta (brillo, satinado o mate) aplicado sobre una zona concreta que viaja en su propia plancha y reacciona a la luz en Folio 3D.

**Bucle de convergencia.** Ciclo (máximo cinco vueltas) donde Postext coloca bloques, detecta conflictos y aplica el ajuste de menor coste hasta estabilizar la geometría.

**Burasagari (puntuación colgante).** Regla tipográfica japonesa que permite colgar una coma o un punto ligeramente fuera del margen final de la línea para mantener la densidad uniforme.

**Cabecera viva (*running head*).** Línea superior que muestra el título del libro en páginas pares y el capítulo en impares mediante marcadores como `{chapterTitle}`.

**Calibre de papel.** Grosor físico real de una hoja medido en micrómetros (µm). Combinado con el número de páginas determina el ancho exacto del lomo del libro en la cubierta de imprenta y en la vista interactiva Folio 3D.

**Capitular (*drop cap*).** Letra inicial de un capítulo compuesta a gran tamaño que ocupa varias líneas del primer párrafo (`headings.levels[].dropCap`), a menudo seguida de unas palabras en versalitas.

**Colofón.** Nota editorial al principio o al final de un libro que recoge las tipografías empleadas, los datos de producción y la licencia de la edición.

**Color de parte (`band`).** Token dinámico redefinido en cada `:::part` con `palette` que tiñe portadillas, bandas, epígrafes, folios y citas de esa sección.

**Conector dinámico (`connector`).** Línea recta, codo ortogonal o árbol vectorial que une dos marcos en una página compuesta y se mantiene enganchado aunque el texto cambie de altura.

**Configuración por capas.** Mecanismo que separa los ajustes comunes del libro (`config`) de las pequeñas diferencias propias de cada idioma o escritura (`localized.<idioma>.config`) dentro de un mismo archivo `.postext`.

**Corte (*trim*).** Tamaño físico final del libro después de pasar por la guillotina de la imprenta (por ejemplo, 210 × 280 mm en esta guía).

**CSL (*Citation Style Language*).** Estándar abierto que usa `postext-citeproc` para formatear citas bibliográficas (`[@clave]`) y listas de referencias según normas como APA, Chicago o IEEE.

**EPUB 3 (fijo y fluido).** Estándar abierto de libro electrónico. En modo *fijo* reproduce fielmente el pliego impreso; en modo *fluido* permite que el lector ajuste cuerpo, fuente y márgenes en cualquier dispositivo.

**Flotante.** Figura, tabla, vídeo o recuadro citado con `:ref{id="…"}` que el motor coloca en el primer hueco disponible posterior a su mención, nunca antes de la frase que lo llama.

**Flujo continuo.** Composición donde párrafos, listas, notas y flotantes avanzan automáticamente de una columna y página a la siguiente, frente a las páginas compuestas por plantillas.

**Folio y Folio 3D.** *Folio* es el número impreso de una página. **Folio 3D** es además el visor tridimensional sobre WebGL2 que simula papel, gramaje, encuadernación, troqueles, tintas metálicas e iluminación de estudio.

**Furigana (ruby).** Anotación fonética pequeña situada sobre o junto a un ideograma japonés para indicar su lectura, escrita en Postext con la sintaxis `{kanji|lectura}`.

**Gris tipográfico.** Sensación visual de densidad uniforme que ofrece un bloque de texto bien compuesto cuando el espaciado entre palabras y el interlineado guardan un ritmo constante sin grietas blancas.

**Guionado (*hyphenation*).** División automática de palabras al final de línea según las reglas del idioma para evitar huecos en texto justificado.

**Huérfana, viuda y línea corta (*runt*).** Los tres defectos clásicos: primera línea aislada al pie, última aislada en cabeza y palabra breve colgando al final de párrafo.

**IDML.** Formato abierto basado en XML de Adobe InDesign que Postext puede exportar (para acabado en estudio) e inspeccionar al migrar libros existentes.

**Kashida.** Estiramiento caligráfico de los trazos de enlace entre letras árabes que permite justificar líneas sin dividir palabras ni añadir espacios artificiales.

**Kinsoku.** Conjunto de reglas tipográficas de chino y japonés que prohíben abrir una línea con signos de cierre o terminarla con signos de apertura.

**Knuth–Plass.** Algoritmo de programación dinámica (en WebAssembly) que evalúa cada párrafo con cajas, gomas y penalizaciones para elegir cortes de línea uniformes.

**Lámina (`plate`).** Ilustración en página propia (o a sangre completa sin cabeceras ni folios) tras su citación.

**Lomo automático.** Ancho del lomo calculado a partir de las páginas reales, el calibre del papel (`folio.paper`) y la encuadernación (`production`).

**Maquetación de edición (`editing: true`).** Modo de composición de `PostextContent` que conserva espacios finales colgantes (`hangingSpaces`), espacios iniciales y párrafos o partes vacías de ejercicios como paradas reales para el cursor al escribir sobre la página.

**Maquetación por adelantado.** Vía rápida del editor (`createPageEditor`) que recalcula el párrafo activo en ~8 ms mientras el Web Worker recompone el capítulo.

**Marcadores dinámicos.** Etiquetas entre llaves (`{chapterTitle}`, `{pageNumber}`, `{attr.lead}`) que rellenan portadas, aperturas y cabeceras desde el manuscrito.

**Márgenes en espejo (`mirror: true`).** Regla que interpreta los márgenes como *interior* (lomo) y *exterior* (corte), intercambiándolos entre par e impar.

**Medianil (*gutter*).** Espacio en blanco que separa dos columnas vecinas dentro de una página, o el margen central junto al pliegue del lomo en un pliego abierto.

**Medida.** Anchura útil de una columna de texto. Para una lectura extensa y descansada conviene mantenerla entre 45 y 75 caracteres por línea.

**OffsetMap.** Mapa serializable en JSON devuelto por `applyEdits()` que permite trasladar cualquier posición UTF-16 (cursores, selecciones o puntos de lectura) desde una revisión anterior a la nueva mediante `mapOffset()`.

**Overscan.** Páginas adyacentes por encima y por debajo de la vista que `postext-viewer` mantiene pintadas (dos por defecto) para ofrecer desplazamiento fluido con memoria acotada.

**Página compuesta.** Página gobernada por una plantilla (`pageTemplates`) con marcos con nombre (`:::frame{slot="…"}`), retículas repetibles y conectores, donde la forma vive en la configuración y el texto en el Markdown.

**Paquete `.postext`.** Archivo ZIP abierto y autocontenido que reúne `preset.json`, capítulos Markdown por idioma, recursos gráficos, fuentes tipográficas y textos de cubierta (`cover.md`).

**Paridad (verso y recto).** Posición de una página dentro de un libro abierto: las páginas pares (**verso**) caen siempre a la izquierda y las impares (**recto**) a la derecha.

**PDF/UA y PDF/X.** Dos estándares que genera Postext: **PDF/UA** aporta accesibilidad para lectores de pantalla; **PDF/X** prepara el archivo para imprenta con ICC, CMYK, sangrado y tintas planas.

**PostextViewer (`postext-viewer`).** Paquete oficial del visor incrustable de páginas que virtualiza el pintado en canvas por ventana deslizante, traduce selecciones y clics a rangos Markdown y admite marcas, capas y edición en vivo.

**Preflight.** Auditoría automática previa a imprenta que verifica resolución de imágenes (300 ppp), espacio de color, negro puro en texto, sangrados y trazos finos antes de exportar.

**Ranura de diseño.** Composición vectorial declarativa (cajas, filetes, imágenes y textos con marcadores) usada en portadas, aperturas, portadillas y cabeceras vivas.

**Rejilla de línea base.** Ritmo vertical común basado en el interlineado del cuerpo sobre el que se asientan todas las líneas de texto para quedar alineadas entre columnas y a través del papel.

**Revisión (panel).** Auditoría en vivo del Sandbox —equivalente a `postext check`— que señala desbordes, contraste insuficiente, imágenes de baja resolución o marcos solapados con salto al Markdown.

**Sangrado (*bleed*).** Margen exterior de 3 mm que sobresale de la línea de corte final para que fondos, bandas y fotografías lleguen hasta el borde guillotinado sin hilos blancos.

**SCORM.** Estándar de cursos interactivos compatible con Moodle, generado desde el Sandbox a partir de libros con ejercicios `:::exercise`.

**Sobreimpresión (*overprint*).** Regla de preimpresión por la que una tinta (como el negro del texto o un barniz) se imprime encima del fondo en lugar de calarlo, evitando halos blancos por registro.

**TapesKey.** Identificador de capítulo en el worker (`createLayoutWorker`) que graba las medidas por párrafo y reutiliza las páginas intactas sin parpadeos en `setDocument()`.

**TextRect.** Fragmento de geometría devuelto por `rangeRects()` por cada tramo continuo de línea, con su caja `rect`, su polígono exacto `quad` (para rotación o vertical), su `baseline` y su cuerpo `fontSize`.

**Tinta plana (*spot ink*).** Tinta independiente de CMYK (como `PANTONE 871 C` en esta guía) que viaja en su propia plancha `Separation` en el PDF/X.

**Troquel (`diecut`).** Corte físico o ventana perforada sobre una o varias hojas, definido en `dieCuts.shapes` para que el texto rodee el hueco y el PDF incluya la plancha técnica `CutContour`.

**Verovio.** Biblioteca de grabado musical vectorial integrada bajo demanda en Postext para componer partituras escritas en ABC, MusicXML, MEI o Humdrum.

**WebMCP.** Interfaz de herramientas del Sandbox que permite a un agente de inteligencia artificial inspeccionar, corregir y editar libros en vivo dentro del navegador.

**Zona segura (`safeArea`).** Rectángulo sobre una fotografía o viñeta que protege el motivo principal para que el motor recorte bordes sin dañar lo esencial.
