# Регистрации Boost.Python

Срез объявлений из !refactor. Номера относятся к версии T00. Перегрузки записаны отдельно. Наличие объявления не означает реализацию.

## AnimatedObject_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|17|`AnimatedObject`|type|
|18|`AnimatedObject._release`|def|
|19|`AnimatedObject.update`|def|
|21|`AnimatedObject.add_sequence`|def|
|24|`AnimatedObject.add_large_sequence`|def|
|27|`AnimatedObject.add_sound_sequence`|def|
|30|`AnimatedObject.add_large_sound_sequence`|def|
|33|`AnimatedObject.add_video_sound_sequence`|def|
|36|`AnimatedObject.sequences`|def_readwrite|
|37|`AnimatedObject.states`|def_readwrite|
|38|`AnimatedObject.is_inside_zregion`|def_readwrite|
|40|`AnimatedObject.state`|add_property|

## Engine/sound/sound.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|86|`Sound`|type|
|87|`Sound.group`|add_property|
|90|`Sound.render`|def|
|92|`Sound.position`|add_property|
|94|`Sound.looped`|add_property|
|96|`Sound.prolonged`|add_property|
|98|`Sound.nonpositionable`|add_property|
|101|`Sound.is_playing`|add_property|
|102|`Sound.is_over`|add_property|
|104|`Sound.play`|def|
|105|`Sound.stop`|def|
|106|`Sound.rewind`|def|
|108|`Sound.volume`|add_property|
|110|`Sound.pan`|add_property|
|112|`Sound.pitch`|add_property|

## GameObject_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|13|`ResourceType`|type|
|14|`ResourceType.RESOURCE_TYPE_PNG`|value|
|15|`ResourceType.RESOURCE_TYPE_WAV`|value|
|16|`ResourceType.RESOURCE_TYPE_RGN`|value|
|17|`ResourceType.RESOURCE_TYPE_PTH`|value|
|18|`ResourceType.RESOURCE_TYPE_OGG`|value|
|22|`GameObject`|type|
|23|`GameObject.update`|def|
|24|`GameObject.begin_update`|def|
|25|`GameObject.update_children`|def|
|26|`GameObject.update_sounds`|def|
|27|`GameObject.end_update`|def|
|28|`GameObject._release`|def|
|30|`GameObject.add_sound`|def|
|31|`GameObject.add_music`|def|
|32|`GameObject.add_streaming_sound`|def|
|34|`GameObject.objects`|def_readwrite|
|35|`GameObject.sounds`|def_readwrite|
|36|`GameObject.position`|def_readwrite|
|37|`GameObject.scale`|def_readwrite|
|38|`GameObject.rotation`|def_readwrite|
|40|`GameObject.absolute_position`|add_property|
|41|`GameObject.absolute_rotation`|add_property|
|43|`GameObject.enable_effect`|add_property|
|45|`GameObject.set_effect_float`|def|
|46|`GameObject.set_effect_int`|def|
|47|`GameObject.set_effect_matrix`|def|
|48|`GameObject.set_effect_vector`|def|
|49|`GameObject.set_effect_vec2`|def|
|50|`GameObject.set_effect_sequence`|def|
|52|`GameObject.set_effect_technique`|def|
|53|`GameObject.load_effect`|def|
|58|`ResourceId`|type|
|59|`ResourceId.init<const char *, ResourceType>(`|operator/init|
|62|`objects_dict`|type|
|63|`objects_dict.__setitem__`|def|
|66|`objects_dict_with_nodes`|type|
|67|`objects_dict_with_nodes.__setitem__`|def|

## Helpers_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|9|`tanita2_dict`|type|
|10|`tanita2_dict.__len__`|def|
|11|`tanita2_dict.__getitem__`|def|
|12|`tanita2_dict.__setitem__`|def|
|13|`tanita2_dict.__delitem__`|def|
|14|`tanita2_dict.clear`|def|
|15|`tanita2_dict.has_key`|def|
|16|`tanita2_dict.iterkeys`|def|
|17|`tanita2_dict.itervalues`|def|
|18|`tanita2_dict.iteritems`|def|
|19|`tanita2_dict.swap`|def|
|20|`tanita2_dict.push_front`|def|

## Ingame/textRenderer.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|20|`TextRenderObject`|type|
|21|`TextRenderObject.loadFont`|def|
|22|`TextRenderObject.setText`|def|
|23|`TextRenderObject.setTextWidth`|def|
|24|`TextRenderObject.enableCenterAlign`|def|
|25|`TextRenderObject.disableCenterAlign`|def|
|27|`TextRenderObject.sequence`|add_property|

## LayerImage_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|12|`LayerImage`|type|
|13|`LayerImage._release`|def|
|14|`LayerImage.update`|def|
|15|`LayerImage.load_image`|def|
|16|`LayerImage.direct_load_image`|def|
|17|`LayerImage.sequence`|def_readwrite|

## PathFindRegion_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|11|`PathFindRegion`|type|
|12|`PathFindRegion.update`|def|
|13|`PathFindRegion.find_path`|def|
|14|`PathFindRegion.is_point_inside`|def|
|16|`PathFindRegion.block_regions`|def_readwrite|

## Path_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|10|`KeyPoint`|type|
|11|`KeyPoint.init<>(`|operator/init|
|12|`KeyPoint.index`|def_readwrite|
|13|`KeyPoint.speed`|def_readwrite|
|15|`KeyPoint.reached`|def_readonly|
|18|`KeyPointList`|type|
|19|`KeyPointList.__getitem__`|def|
|20|`KeyPointList.__setitem__`|def|
|21|`KeyPointList.__delitem__`|def|
|22|`KeyPointList.__len__`|def|
|24|`KeyPointList.has_key`|def|
|25|`KeyPointList.iterkeys`|def|
|26|`KeyPointList.itervalues`|def|
|27|`KeyPointList.iteritems`|def|
|31|`Path`|type|
|32|`Path.update`|def|
|33|`Path.attach`|def|
|34|`Path.detach`|def|
|36|`Path.stop`|def|
|37|`Path.play`|def|
|39|`Path.is_playing`|def_readonly|
|40|`Path.key_points`|def_readonly|
|42|`Path.enable_hack`|def_readwrite|
|43|`Path.affect_position`|def_readwrite|
|44|`Path.affect_rotation`|def_readwrite|
|45|`Path.relative_movement`|def_readwrite|
|46|`Path.relative_rotation`|def_readwrite|
|48|`Path.reversed`|add_property|

## PointContainer_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|11|`PointContainer`|type|
|12|`PointContainer._release`|def|
|13|`PointContainer.__len__`|def|
|14|`PointContainer.__getitem__`|def|
|15|`PointContainer.__setitem__`|def|
|16|`PointContainer.insert`|def|
|17|`PointContainer.__delitem__`|def|
|18|`PointContainer.clear`|def|
|19|`PointContainer.push`|def|
|20|`PointContainer.load`|def|
|21|`PointContainer.__nonzero__`|def|
|22|`PointContainer.__iter__`|def|

## Point_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|10|`Point`|type|
|11|`Point.update`|def|
|12|`Point.bezier`|def|

## Python_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|92|`_PythonLogger`|type|
|93|`_PythonLogger.write`|def|
|94|`_PythonLogger.write_warning`|def|
|95|`_PythonLogger.write_debug`|def|
|96|`_PythonLogger.write_error`|def|
|97|`_PythonLogger.traceback`|def|
|98|`_PythonLogger.separator`|def|
|99|`_PythonLogger.engine_traceback`|def|
|160|`pause`|def|
|161|`resume`|def|
|163|`quit_game`|def|
|164|`save_screenshot`|def|
|165|`set_sound_volume`|def|
|166|`set_music_volume`|def|
|167|`set_video_volume`|def|
|168|`setCursorAcceleration`|def|
|170|`show_cursor`|def|
|173|`vec2`|type|
|174|`vec2.init<const D3DXVECTOR2 &>(`|operator/init|
|176|`vec2.self += other<D3DXVECTOR2>(`|operator/init|
|177|`vec2.self -= other<D3DXVECTOR2>(`|operator/init|
|178|`vec2.self *= float(`|operator/init|
|179|`vec2.self /= float(`|operator/init|
|181|`vec2.-self`|operator/init|
|183|`vec2.self + other<D3DXVECTOR2>(`|operator/init|
|184|`vec2.self - other<D3DXVECTOR2>(`|operator/init|
|185|`vec2.self * float(`|operator/init|
|186|`vec2.self / float(`|operator/init|
|188|`vec2.self == other<D3DXVECTOR2>(`|operator/init|
|189|`vec2.self != other<D3DXVECTOR2>(`|operator/init|
|191|`vec2.self_ns::str(self`|operator/init|
|193|`vec2.x`|def_readwrite|
|194|`vec2.y`|def_readwrite|

## Region_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|11|`Region`|type|
|12|`Region.update`|def|
|14|`Region.is_inside`|def|
|15|`Region.is_box_intersect`|def|
|16|`Region.is_point_inside`|def|

## Sources/graphics/sequenceManager/sequenceBase.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|14|`Sequence`|type|
|15|`Sequence.render`|def|
|16|`Sequence.is_inside`|def|
|17|`Sequence.play`|def|
|18|`Sequence.stop`|def|
|20|`Sequence.position`|add_property|
|22|`Sequence.bounding_box`|add_property|
|24|`Sequence.fps`|add_property|
|26|`Sequence.frame`|add_property|
|28|`Sequence.looped`|add_property|
|30|`Sequence.reversed`|add_property|
|32|`Sequence.vertical_flip`|add_property|
|34|`Sequence.horizontal_flip`|add_property|
|36|`Sequence.frame_count`|add_property|
|37|`Sequence.is_playing`|add_property|
|38|`Sequence.is_over`|add_property|

## State_.cpp

|Строка|Имя|Регистрация|
|---|---|---|
|15|`State`|type|
|19|`State.sequence`|def_readwrite|
|20|`State.on_enter`|add_property|
|21|`State.on_update`|add_property|
|22|`State.on_exit`|add_property|
|23|`State.link`|add_property|
|26|`empty_function`|def|
