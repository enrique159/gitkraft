# Distribución y verificación de versiones

[Guía principal](../../agents-instructions.md) · [Entorno](entorno.md) · [Seguridad](../arquitectura/seguridad.md)

Una plataforma objetivo pasa a estar soportada cuando se genera, instala y valida su paquete. Aún no se han publicado versiones. Formatos de instalación, arquitecturas de CPU, versión mínima del sistema, firma y canal de actualización están pendientes de decisión.

## Antes de empaquetar

- [ ] Alinear versión y metadatos entre los manifiestos. Revisar archivos de bloqueo, licencias, recursos y dependencias incluidas.
- [ ] Confirmar que el paquete utiliza recursos locales de producción, permisos mínimos y configuración de red prevista. Excluir datos de prueba, credenciales y herramientas de diagnóstico de desarrollo.
- [ ] Revisar cambios incompatibles en preferencias y mecanismos de migración. Mantener una vía para recuperar la configuración anterior.
- [ ] Verificar los [requisitos de distribución de Tauri](https://v2.tauri.app/distribute/) para cada destino. Mantener claves de firma fuera del árbol y de los registros.

## Prueba del paquete instalado

1. Abrir la aplicación desde el lanzador del sistema en un entorno limpio. Confirmar versión, permisos, detección de Git y diagnóstico si falta un requisito.
2. Recorrer las capacidades de los hitos incluidos con repositorios temporales. Probar rutas con espacios y Unicode, tema del sistema y acceso por teclado.
3. Comprobar apertura sin conexión, cambio de repositorio, cierre sin procesos huérfanos y reapertura de preferencias. Comparar inicio y reposo con la referencia disponible.
4. Para actualizaciones, probar instalación sobre la versión anterior y recuperación ante un fallo de migración. Verificar que desinstalar o volver a una versión previa no toque repositorios del usuario.

## Evidencias y publicación

Registrar por artefacto la revisión, versión, sistema y arquitectura, formato, tamaño, verificación de firma aplicable, pruebas realizadas y limitaciones. Redactar notas con cambios visibles, incidencias conocidas y requisitos. No anunciar plataformas sin validar.

Si se propone un actualizador, documentar antes su origen, firma, consentimiento, comportamiento sin conexión y procedimiento ante una versión defectuosa. Ante indicios de pérdida de datos, detener la distribución afectada, registrar la reproducción con datos sintéticos y evaluar la recuperación antes de reanudarla.

### Evidencia local de H5

En macOS arm64 se generó un `.app` de 9,47 MiB y un `.dmg` de 4,33 MiB para GitKraft 0.1.0. El `.app` abrió y mostró Configuración y sus atajos predeterminados. Se compiló con `--no-sign`; no se instaló desde el DMG ni se probó en un usuario o sistema limpio. H5 no anuncia una distribución estable hasta contar con firma/notarización y repetir el recorrido desde el instalador.
