"""Modela la consola de la web y la fotografía de frente.

blender -b --factory-startup -P scripts/console.py -- carpeta [puntos por unidad]

Las fotos de web/src/console salen de aquí, pasadas a WebP y con la sombra
fundida hacia el borde. Una unidad es un píxel del juego, igual que --px en web/src/console.css: las
medidas de aquí y las de allí tienen que coincidir. El centro es (94, 114).
"""

import math
import sys

import bpy

OUT, *rest = sys.argv[sys.argv.index("--") + 1 :]
DENSITY = int(rest[0]) if rest else 8
WIDTH, HEIGHT, MARGIN = 188, 228, 20
TOP = 16  # altura de la cara de la consola
PAD = (38, 194)
BUTTONS = {"a": (164, 182), "b": (136, 196)}
PILLS = {"select": (77, 213), "start": (111, 213)}

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


def place(x, y, z=0.0):
    """De las medidas de la web (y hacia abajo) a las de Blender."""
    return (x - WIDTH / 2, HEIGHT / 2 - y, z)


def linear(color):
    channels = [int(color[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels] + [1]


def plastic(name, color, roughness, coat=0.0, grain=0.0):
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = linear(color)
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Coat Weight"].default_value = coat
    shader.inputs["Coat Roughness"].default_value = 0.15
    if grain:
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 1.6
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = grain
        bump.inputs["Distance"].default_value = 0.05
        place_node = nodes.new("ShaderNodeTexCoord")
        links.new(place_node.outputs["Object"], noise.inputs["Vector"])
        links.new(noise.outputs["Fac"], bump.inputs["Height"])
        links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    return material


SHELL = plastic("carcasa", "#ff6512", 0.36, grain=0.12)
CREAM = plastic("crema", "#f7e3c4", 0.3, coat=0.25)
GLASS = plastic("cristal", "#050308", 0.2, coat=0.15)
GAP = plastic("hueco", "#3a1204", 0.8)


def outline(width, height, radii, steps=20):
    """Contorno de un rectángulo con cada esquina a su aire."""
    corners = [(1, 1, 0), (-1, 1, 90), (-1, -1, 180), (1, -1, 270)]
    points = []
    for (sx, sy, start), radius in zip(corners, radii):
        cx, cy = sx * (width / 2 - radius), sy * (height / 2 - radius)
        for i in range(steps + 1):
            angle = math.radians(start + 90 * i / steps)
            points.append((cx + radius * math.cos(angle), cy + radius * math.sin(angle)))
    return points


def cross(size, arm, radius):
    """Contorno de la cruceta."""
    half, inner = size / 2, arm / 2
    points = []
    for quarter in range(4):
        turn = math.radians(90 * quarter)
        side = []
        for sign, start in ((-1, -90), (1, 0)):
            cx, cy = half - radius, sign * (inner - radius)
            for i in range(9):
                angle = math.radians(start + 90 * i / 8)
                side.append((cx + radius * math.cos(angle), cy + radius * math.sin(angle)))
        side.append((inner, inner))
        points += [
            (x * math.cos(turn) - y * math.sin(turn), x * math.sin(turn) + y * math.cos(turn))
            for x, y in side
        ]
    return points


def solid(name, points, position, bottom, top, bevel, material, segments=10):
    mesh = bpy.data.meshes.new(name)
    count = len(points)
    vertices = [(x, y, bottom) for x, y in points] + [(x, y, top) for x, y in points]
    faces = [tuple(reversed(range(count))), tuple(range(count, 2 * count))]
    faces += [(i, (i + 1) % count, (i + 1) % count + count, i + count) for i in range(count)]
    mesh.from_pydata(vertices, [], faces)
    item = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(item)
    item.location = place(*position)
    item.data.materials.append(material)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    modifier = item.modifiers.new("canto", "BEVEL")
    modifier.width = bevel
    modifier.segments = segments
    modifier.limit_method = "ANGLE"
    modifier.angle_limit = math.radians(50)
    normals = item.modifiers.new("normales", "WEIGHTED_NORMAL")
    normals.keep_sharp = True
    return item


def round_button(name, position, radius=13.5, height=5, edge=3, hollow=1.5):
    """Botón torneado: canto redondo y un hoyo suave donde apoya el dedo."""
    profile = [(radius, -6)]
    for i in range(17):
        angle = math.radians(90 * i / 16)
        profile.append((radius - edge + edge * math.cos(angle), height - edge + edge * math.sin(angle)))
    inner = radius - edge
    for i in range(1, 25):
        distance = inner * (1 - i / 24)
        profile.append((distance, height - hollow * (0.5 + 0.5 * math.cos(math.pi * distance / inner))))
    sides, count = 128, len(profile)
    vertices = [
        (r * math.cos(2 * math.pi * k / sides), r * math.sin(2 * math.pi * k / sides), z)
        for k in range(sides)
        for r, z in profile
    ]
    faces = [
        (k * count + i, (k + 1) % sides * count + i, (k + 1) % sides * count + i + 1, k * count + i + 1)
        for k in range(sides)
        for i in range(count - 1)
    ]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    item = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(item)
    item.location = place(*position, TOP)
    item.data.materials.append(CREAM)
    return item


def dish(item, position, radius, depth, top, material):
    """Hunde un plato redondo en una pieza cuya cara está a la altura `top`."""
    sphere = (radius**2 + depth**2) / (2 * depth)
    bpy.ops.mesh.primitive_uv_sphere_add(
        segments=192, ring_count=96, radius=sphere, location=place(*position, top + sphere - depth)
    )
    cutter = bpy.context.object
    bpy.ops.object.shade_smooth()
    cutter.data.materials.append(material)
    cutter.hide_render = True
    cut = item.modifiers.new("plato", "BOOLEAN")
    cut.object = cutter
    cut.solver = "EXACT"


# Carcasa: hombros cerrados y base ancha y redonda, igual a los dos lados.
shell = solid("carcasa", outline(188, 228, (15, 15, 36, 36)), (94, 114), 0, TOP, 6, SHELL, 16)
shell.modifiers.remove(shell.modifiers["normales"])
dish(shell, PAD, 27.5, 5, TOP, SHELL)

solid("junta", outline(177.4, 157.4, (9.7,) * 4), (94, 84), TOP - 1, TOP + 0.15, 0.1, GAP, 2)
solid("cristal", outline(176, 156, (9,) * 4), (94, 84), TOP - 1, TOP + 1.1, 0.9, GLASS)

pad = solid("cruceta", cross(47, 16, 3.5), PAD, -4, 4, 1.8, CREAM)
pad.location.z = TOP - 0.4

presses = {}
for name, position in BUTTONS.items():
    ring = outline(29, 29, (14.49,) * 4, 32)
    solid(f"hueco {name}", ring, position, TOP - 1, TOP + 0.12, 0.05, GAP, 2)
    presses[name] = round_button(name, position)
for name, position in PILLS.items():
    pill = outline(28, 10.5, (5.24,) * 4, 24)
    ring = outline(29.6, 12.1, (6.04,) * 4, 24)
    solid(f"hueco {name}", ring, position, TOP - 1, TOP + 0.12, 0.05, GAP, 2)
    presses[name] = solid(name, pill, position, TOP - 5, TOP + 2.6, 1.6, CREAM)

# El suelo solo recoge la sombra.
bpy.ops.mesh.primitive_plane_add(size=2000, location=(0, 0, 0))
bpy.context.object.is_shadow_catcher = True


def light(name, position, size, power, target=(0, 0, 0)):
    data = bpy.data.lights.new(name, "AREA")
    data.shape = "RECTANGLE"
    data.size, data.size_y = size
    data.energy = power
    item = bpy.data.objects.new(name, data)
    scene.collection.objects.link(item)
    item.location = position
    aim = item.constraints.new("TRACK_TO")
    empty = bpy.data.objects.new(f"{name} mira", None)
    scene.collection.objects.link(empty)
    empty.location = target
    aim.target = empty
    aim.track_axis, aim.up_axis = "TRACK_NEGATIVE_Z", "UP_Y"


light("principal", (-150, 230, 420), (200, 200), 2_500_000)
light("relleno", (300, -60, 260), (260, 260), 300_000)
light("filo", (60, 330, 60), (420, 40), 500_000)
scene.world = bpy.data.worlds.new("mundo")
scene.world.use_nodes = True
background = scene.world.node_tree.nodes["Background"]
background.inputs["Color"].default_value = linear("#e9e2ff")
background.inputs["Strength"].default_value = 0.45

camera = bpy.data.objects.new("camara", bpy.data.cameras.new("camara"))
scene.collection.objects.link(camera)
camera.data.type = "ORTHO"
camera.data.ortho_scale = max(WIDTH, HEIGHT) + 2 * MARGIN
camera.location = (0, 0, 600)
camera.data.clip_end = 2000
scene.camera = camera

render = scene.render
render.engine = "CYCLES"
render.film_transparent = True
render.resolution_x = (WIDTH + 2 * MARGIN) * DENSITY
render.resolution_y = (HEIGHT + 2 * MARGIN) * DENSITY
render.image_settings.file_format = "PNG"
render.image_settings.color_mode = "RGBA"
scene.view_settings.view_transform = "Standard"
scene.cycles.samples = 160
scene.cycles.use_denoising = True
preferences = bpy.context.preferences.addons["cycles"].preferences
for kind in ("OPTIX", "CUDA"):
    try:
        preferences.compute_device_type = kind
        preferences.get_devices()
        for device in preferences.devices:
            device.use = device.type != "CPU"
        scene.cycles.device = "GPU"
        break
    except TypeError:
        continue


def shoot(name, box=None):
    """Fotografía todo o solo un recuadro (x, y, ancho, alto), en medidas de la web."""
    full_width, full_height = WIDTH + 2 * MARGIN, HEIGHT + 2 * MARGIN
    render.use_border = render.use_crop_to_border = box is not None
    if box:
        x, y, width, height = box
        render.border_min_x = (x + MARGIN) / full_width
        render.border_max_x = (x + MARGIN + width) / full_width
        render.border_min_y = 1 - (y + MARGIN + height) / full_height
        render.border_max_y = 1 - (y + MARGIN) / full_height
    render.filepath = f"{OUT}/{name}.png"
    bpy.ops.render.render(write_still=True)


shoot("reposo")
if "--solo-reposo" not in rest:
    for name, item in presses.items():
        item.location.z -= 2.9 if name in BUTTONS else 1.9
    shoot("hundidos", (62, 162, 126, 66))
    # En el orden de las agujas del reloj, empezando por arriba.
    for i in range(8):
        angle = math.radians(45 * i)
        pad.rotation_euler = (-math.cos(angle) * math.radians(7), math.sin(angle) * math.radians(7), 0)
        pad.location.z = TOP - 1.2
        shoot(f"cruceta-{i}", (8, 164, 60, 60))
