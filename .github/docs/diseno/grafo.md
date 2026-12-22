# Grafo de commits

[Guía principal](../../agents-instructions.md) · [Rendimiento](../ingenieria/rendimiento.md)

El grafo debe permitir identificar dónde está HEAD, qué ramas contienen trabajo distinto y cómo se enlazan los padres de un merge. Mantener un orden vertical común entre líneas, mensajes y metadatos.

## Lectura de una fila

Cada fila muestra el autor entre el asunto y las referencias. Si el panel mide 480 px o menos, el autor aparece debajo del asunto sin cambiar la altura de la fila. Al pasar el puntero sobre un nombre recortado se muestra completo.

```text
●╮   9ad731e   Integra pagos      [HEAD → main]    Ana    hoy
│●   c031a82   Valida importe     [pagos]          Leo    ayer
●│   401b08c   Ajusta impuestos                    Ana    ayer
●╯   18f36b4   Crea carrito                        Leo    lunes
```

Ejemplo esquemático con dos padres. Al seleccionar el merge, el inspector permite comparar con cualquiera de ellos. La abreviatura sirve para leer. Las operaciones usan el identificador completo. Mostrar fecha exacta y zona horaria en el detalle.

## Datos y trazado

1. Rust solicita una página en orden topológico y entrega identificadores, padres ordenados, referencias y metadatos mínimos. Fijar los puntos de partida durante la consulta. Si cambian las referencias, ofrecer actualizar.
2. Asignar un carril a cada continuación pendiente. Al procesar una fila, reutilizar el carril del primer padre cuando sea posible y reservar o unir carriles para los demás padres. Mantener visibles las uniones y los cruces.
3. Conservar en el límite de página las continuaciones y el cursor. La siguiente página debe proseguir las líneas sin reasignar el color de ramas ya visibles. Verificar que el resultado coincide con el recorrido sin cortes.
4. Dibujar únicamente las filas visibles y un margen pequeño. Empezar con trazos SVG por segmento visible y filas HTML accesibles. Evaluar Canvas solo si el perfilado justifica el cambio.
5. Mantener una separación visual entre la línea activa y las vecinas mediante grosor, contorno y marcador. Identificar las ramas por sus etiquetas, ya que un mismo carril puede reutilizarse para distintas líneas de desarrollo.

H1 carga 100 filas por página y conserva los carriles de la página anterior. El inspector permite comparar con cualquiera de los padres del merge y saltar a los padres que ya están cargados. Las etiquetas de referencia y la marca de límite superficial se muestran junto al asunto.

## Interacción y casos límite

- Seleccionar una fila abre detalles. Resaltar sus conexiones inmediatas. Permitir copiar el identificador, saltar a cada padre y volver sin perder el desplazamiento.
- Para comparar dos commits, marcar explícitamente base y destino. Cambiar el orden invierte el diff.
- Si un filtro omite padres, indicar la discontinuidad o mostrar una lista de resultados con «Ver en el grafo». No inventar parentescos. Diferenciar un límite de clon superficial de una raíz conocida.
- En escritorio la búsqueda recorre las referencias conocidas y devuelve páginas de coincidencias por asunto, autor, referencia o identificador. La vista web filtra sus filas de demostración. Si el resultado todavía no está cargado en el grafo, «Ver en el grafo» abre el recorrido por sus ancestros y permite volver al historial de todas las referencias.
- En Historial, Cmd/Ctrl + F enfoca el buscador. Con ↓ se pasa al primer resultado y con ↑ y ↓ se recorren las filas. Intro abre el detalle y Esc en el campo limpia la consulta. «Ver en el grafo» quita el filtro y enfoca el grafo con el commit seleccionado, también en ventanas estrechas.
- Probar historia lineal, bifurcación, merge con más de dos padres, varios nombres sobre un commit, fechas desordenadas, HEAD separado, referencias movidas y cortes justo en una unión.
