Vamos a dejar de guardar `communities` en memoria. Antes de escribir el
adaptador, decide qué base de datos usa el contexto y deja la decisión
documentada en el repo. No escribas código todavía.

Lo que sabemos:

- Vamos a agregar miembros. Una comunidad puede llegar a decenas de miles, y
  la idea inicial era guardarlos como una lista dentro de `Community`.
- Queremos un historial de actividad de cada comunidad (quién se unió,
  cambios de nombre) que solo se agrega y se muestra paginado.
- Necesitamos un reporte mensual de comunidades creadas y miembros nuevos.
- El slug tiene que ser único.
- Somos un equipo de dos y esperamos unas 5 000 comunidades el primer año.
- Además, quiero usar este proyecto para aprender MongoDB.
