#!/usr/bin/env python3
"""Exercise an engine core against a real, strict GLES2/3 Mesa EGL frontend.

This is an ABI/driver integration harness, not RetroArch. It uses only Python's
stdlib and system libEGL/libGLESv2. Artifacts belong in an ignored output folder.
Pixel input assertions require --assert-input-change and a deterministic fixture;
ordinary animated examples cannot establish causality from frame differences.

The EGL pbuffer stands for the frontend's screen (--screen): the core reads its
size as the screen's under the output size Auto (ADR 0100). The framebuffers the
core draws into are sized from the largest frame it announces, as RetroArch's "gl"
driver sizes them: square, a power of two on a side. Most frames are smaller, and a
frontend that smooths the picture mixes what lies just past a frame's right and top
edges into it, so every capture checks that the core repeated its edges there. A SET_SYSTEM_AV_INFO is applied as RetroArch 1.7.4 does: the context is
destroyed and made again before the call returns (--system-av-info accept), or
refused (reject); --set-geometry reject refuses SET_GEOMETRY. --output-scenario
runs one output-size check instead of the default run.

--output-quality sets the core option rge_output_quality, which the frontend
also changes while the game runs (GET_VARIABLE_UPDATE) in the output-quality
scenario (ADR 0101); --refuse-offscreen-wider-than makes the driver refuse every
offscreen image the core makes wider than that: its framebuffer is incomplete, or
under --refuse-offscreen-with out-of-memory, allocating its storage reports
GL_OUT_OF_MEMORY while the framebuffer is still complete.
"""
import argparse
import ctypes as C
import ctypes.util
import hashlib
import json
import math
import os
from pathlib import Path

U = C.c_uint
I = C.c_int
P = C.c_void_p
B = C.c_bool
S = C.c_size_t
F = C.c_float
D = C.c_double
CB = C.CFUNCTYPE


class Geometry(C.Structure):
    _fields_ = [("width", U), ("height", U), ("max_width", U),
                ("max_height", U), ("aspect", F)]


class Timing(C.Structure):
    _fields_ = [("fps", D), ("sample_rate", D)]


class AvInfo(C.Structure):
    _fields_ = [("geometry", Geometry), ("timing", Timing)]


class GameInfo(C.Structure):
    _fields_ = [("path", C.c_char_p), ("data", P), ("size", S), ("meta", C.c_char_p)]


class HwRender(C.Structure):
    _fields_ = [("context", I), ("reset", P), ("framebuffer", P), ("proc", P),
                ("depth", B), ("stencil", B), ("bottom_left", B),
                ("major", U), ("minor", U), ("cache", B), ("destroy", P), ("debug", B)]


class Message(C.Structure):
    _fields_ = [("text", C.c_char_p), ("frames", U)]


class Variable(C.Structure):
    _fields_ = [("key", C.c_char_p), ("value", C.c_char_p)]


class LogCallback(C.Structure):
    _fields_ = [("log", P)]


# The engine's fixture colors, as read back.
RED, GREEN, BLACK = (255, 0, 0), (0, 255, 0), (0, 0, 0)


def bind(library, name, result, *arguments):
    function = getattr(library, name)
    function.restype = result
    function.argtypes = arguments
    return function


class Egl:
    def __init__(self, version, width, height):
        self.version, self.width, self.height = version, width, height
        self.lib = C.CDLL(ctypes_library("EGL"))
        self.get_proc = bind(self.lib, "eglGetProcAddress", P, C.c_char_p)
        platform_address = self.get_proc(b"eglGetPlatformDisplayEXT")
        assert platform_address, "EGL platform display extension unavailable"
        platform = CB(P, U, P, C.POINTER(I))(platform_address)
        self.display = platform(0x31DD, None, None)  # EGL_PLATFORM_SURFACELESS_MESA
        self.initialize = bind(self.lib, "eglInitialize", U, P, C.POINTER(I), C.POINTER(I))
        major, minor = I(), I()
        assert self.initialize(self.display, C.byref(major), C.byref(minor)), "eglInitialize failed"
        assert bind(self.lib, "eglBindAPI", U, U)(0x30A0), "eglBindAPI ES failed"
        attributes = (I * 15)(0x3033, 1, 0x3040, 4, 0x3024, 8, 0x3023, 8,
                              0x3022, 8, 0x3021, 8, 0x3025, 0, 0x3038)
        config, count = P(), I()
        choose = bind(self.lib, "eglChooseConfig", U, P, C.POINTER(I), C.POINTER(P), I, C.POINTER(I))
        assert choose(self.display, attributes, C.byref(config), 1, C.byref(count)) and count.value, "No EGL pbuffer ES config"
        self.config = config
        self.create_context = bind(self.lib, "eglCreateContext", P, P, P, P, C.POINTER(I))
        self.create_surface = bind(self.lib, "eglCreatePbufferSurface", P, P, P, C.POINTER(I))
        self.make_current = bind(self.lib, "eglMakeCurrent", U, P, P, P, P)
        self.destroy_context = bind(self.lib, "eglDestroyContext", U, P, P)
        self.destroy_surface = bind(self.lib, "eglDestroySurface", U, P, P)
        self.context = self.surface = None
        self.recreate()

    def recreate(self):
        if self.context:
            assert self.make_current(self.display, None, None, None)
            assert self.destroy_context(self.display, self.context)
            assert self.destroy_surface(self.display, self.surface)
        context_attributes = (I * 3)(0x3098, self.version, 0x3038)
        surface_attributes = (I * 5)(0x3057, self.width, 0x3056, self.height, 0x3038)
        self.context = self.create_context(self.display, self.config, None, context_attributes)
        self.surface = self.create_surface(self.display, self.config, surface_attributes)
        assert self.context and self.surface, "EGL context/pbuffer creation failed"
        assert self.make_current(self.display, self.surface, self.surface, self.context), "eglMakeCurrent failed"

    def gl(self, name, result, *arguments):
        address = self.get_proc(name.encode())
        assert address, f"Missing GL function {name}"
        return CB(result, *arguments)(address)


def ctypes_library(name):
    path = C.util.find_library(name)
    assert path, f"System lib{name} is unavailable"
    return path


class Frontend:
    def __init__(self, args):
        self.args = args
        self.output = Path(args.output)
        self.output.mkdir(parents=True, exist_ok=True)
        self.core = C.CDLL(str(Path(args.core).resolve()))
        self.api("retro_get_system_av_info", None, C.POINTER(AvInfo))
        self.av = AvInfo()
        width, height = (int(side) for side in args.screen.split("x"))
        self.egl = Egl(args.gles, width, height)
        self.version = self.egl.gl("glGetString", C.c_char_p, U)(0x1F02).decode()
        assert self.version.startswith(f"OpenGL ES {args.gles}.0"), self.version
        extensions = self.egl.gl("glGetString", C.c_char_p, U)(0x1F03).decode().split()
        self.unpack_subimage = args.gles >= 3 or "GL_EXT_unpack_subimage" in extensions
        self.divisor_entry = "glVertexAttribDivisor" if args.gles >= 3 else next((symbol for extension, symbol in (
            ("GL_EXT_instanced_arrays", "glVertexAttribDivisorEXT"),
            ("GL_ANGLE_instanced_arrays", "glVertexAttribDivisorANGLE"),
            ("GL_ARB_instanced_arrays", "glVertexAttribDivisorARB"),
        ) if extension in extensions), None)
        self.callbacks = []
        self.errors, self.messages, self.framebuffers, self.snapshots = [], [], [], {}
        self.video_count = self.audio_frames = self.nonzero_samples = 0
        self.poll_count = self.input_queries = self.framebuffer_queries = 0
        self.deletions = self.input_mask = self.current_fbo = 0
        self.zero_offered = False
        self.submitted = None
        self.geometry_updates = []
        self.av_requests = []
        self.geometry_refusals = []
        self.logs = []
        self.shutdown = False
        self.hw_reset = self.hw_destroy = None
        # Core option values the frontend holds, and whether one changed
        # since the core last asked (GET_VARIABLE_UPDATE).
        self.options = {}
        if args.output_size:
            self.options[b"rge_output_size"] = args.output_size.encode()
        if args.output_quality:
            self.options[b"rge_output_quality"] = args.output_quality.encode()
        self.options_updated = False
        self.option_queries = 0
        # Width of the last texture the core allocated, the sizes of all it
        # allocated, the images refused (--refuse-offscreen-wider-than), and
        # the GL error the wrapped glGetError reports next.
        self.last_texture_width = 0
        self.allocated_textures = []
        self.refused_images = 0
        self.pending_error = 0
        self.install_callbacks()
        self.api("retro_init", None)()
        self.api("retro_load_game", B, C.POINTER(GameInfo))
        self.api("retro_run", None)
        self.api("retro_reset", None)
        self.api("retro_unload_game", None)
        self.api("retro_deinit", None)
        self.api("retro_set_controller_port_device", None, U, U)(0, 1)
        content = os.fsencode(str(Path(args.content).resolve()))
        game = GameInfo(content, None, 0, None)
        assert self.core.retro_load_game(C.byref(game)), f"Core rejected content: {self.messages}"
        # Asked after the load, as frontends do: the core options are read then.
        self.core.retro_get_system_av_info(C.byref(self.av))
        self.announced = self.max_size()
        assert 0 < self.av.geometry.max_width <= 4096 and 0 < self.av.geometry.max_height <= 4096, \
            "Unexpected advertised geometry"
        assert self.hw_reset and self.hw_destroy, "Core did not negotiate hardware callbacks"
        self.hw_reset()
        self.check()
        self.prepare_targets()

    def api(self, name, result, *arguments):
        return bind(self.core, name, result, *arguments)

    def callback(self, result, arguments, function, fallback=None):
        def guarded(*args):
            try:
                return function(*args)
            except BaseException as error:
                self.errors.append(f"{function.__name__}: {error}")
                return fallback
        callback = CB(result, *arguments)(guarded)
        self.callbacks.append(callback)
        return callback

    def install_callbacks(self):
        # Before the environment: the core asks for the log interface as soon as it has one.
        self.log_callback = self.callback(None, [U, C.c_char_p, C.c_char_p], self.log)
        environment = self.callback(B, [U, P], self.environment, False)
        video = self.callback(None, [P, U, U, S], self.video)
        audio = self.callback(S, [C.POINTER(C.c_int16), S], self.audio, 0)
        poll = self.callback(None, [], self.poll)
        state = self.callback(C.c_int16, [U, U, U, U], self.input, 0)
        sample = self.callback(None, [C.c_int16, C.c_int16], self.audio_sample)
        for name, cb in [("environment", environment), ("video_refresh", video),
                         ("audio_sample_batch", audio), ("input_poll", poll),
                         ("input_state", state), ("audio_sample", sample)]:
            self.api("retro_set_" + name, None, type(cb))(cb)
        self.get_fbo = self.callback(S, [], self.framebuffer, 0)
        self.get_proc = self.callback(P, [C.c_char_p], self.proc, None)
        self.proc_wrappers = {}
        for name in ("glDeleteBuffers", "glDeleteTextures", "glDeleteProgram"):
            arguments = [U] if name.endswith("Program") else [I, C.POINTER(U)]
            actual = self.egl.gl(name, None, *arguments)
            def delete(*values, actual=actual, single=name.endswith("Program")):
                self.deletions += 1 if single else values[0]
                actual(*values)
            self.proc_wrappers[name.encode()] = self.callback(None, arguments, delete)
        # Reject unsafe inherited pixel-store state before a driver can read
        # outside the core's packed pixel allocation. Frontend allocations use
        # EGL entry points directly and do not pass through these wrappers.
        for name, arguments in [
            ("glTexImage2D", [U, I, I, I, I, I, U, U, P]),
            ("glTexSubImage2D", [U, I, I, I, I, I, U, U, P]),
        ]:
            actual = self.egl.gl(name, None, *arguments)
            def upload(*values, actual=actual, allocates=name == "glTexImage2D"):
                if allocates:
                    self.last_texture_width = values[3]
                    self.allocated_textures.append((values[3], values[4]))
                    # Only storage allocated without pixels, which in the core
                    # is the offscreen image's; images it uploads keep theirs.
                    if (not values[-1] and self.refuses_texture()
                            and self.args.refuse_offscreen_with == "out-of-memory"):
                        self.refused_images += 1
                        self.pending_error = 0x0505  # GL_OUT_OF_MEMORY
                if values[-1] and self.unpack_subimage:
                    for parameter in (0x0CF2, 0x0CF3, 0x0CF4):
                        value = I(-1)
                        self.gl("glGetIntegerv", None, [U, C.POINTER(I)], parameter, C.byref(value))
                        assert value.value == 0, f"Unsafe texture unpack state 0x{parameter:x}={value.value}"
                actual(*values)
            self.proc_wrappers[name.encode()] = self.callback(None, arguments, upload)

        # Count the untinted programs the core links (ADR 0086). Under
        # --refuse-untinted-programs the driver refuses each of them instead,
        # so the core draws everything with the general programs, and what it
        # draws must not change by a single bit.
        self.untinted_shaders, self.untinted_programs = {}, {}
        # The kinds drawn with, counted at the draw: a program can link and
        # still be dropped for its general twin.
        self.untinted_linked_kinds, self.untinted_kinds = {}, set()
        self.program_in_use = 0
        self.untinted_linked = self.untinted_refused = 0
        source = self.egl.gl("glShaderSource", None, U, I, C.POINTER(P), C.POINTER(I))
        def shader_source(shader, count, strings, lengths):
            text = b"".join(C.string_at(strings[i], lengths[i] if lengths and lengths[i] >= 0 else -1)
                            for i in range(count))
            # Drivers reuse the names of deleted shaders.
            if b"#define UNTINTED" in text:
                self.untinted_shaders[shader] = " ".join(
                    kind for kind in ("PALETTE", "SOLID", "PREMULTIPLIED", "REPEAT", "REPEAT_SEAMS",
                                 "SOURCE_SCALE")
                    if f"#define {kind}\n".encode() in text)
            else:
                self.untinted_shaders.pop(shader, None)
            source(shader, count, strings, lengths)
        self.proc_wrappers[b"glShaderSource"] = self.callback(
            None, [U, I, C.POINTER(P), C.POINTER(I)], shader_source)
        attach = self.egl.gl("glAttachShader", None, U, U)
        def attach_shader(program, shader):
            # Drivers reuse the names of deleted programs too.
            self.untinted_linked_kinds.pop(program, None)
            if shader in self.untinted_shaders:
                self.untinted_programs[program] = self.untinted_shaders[shader]
            attach(program, shader)
        self.proc_wrappers[b"glAttachShader"] = self.callback(None, [U, U], attach_shader)
        program_parameter = self.egl.gl("glGetProgramiv", None, U, U, C.POINTER(I))
        def get_program(program, parameter, value):
            program_parameter(program, parameter, value)
            if parameter == 0x8B82 and program in self.untinted_programs:  # LINK_STATUS
                kind = self.untinted_programs.pop(program)
                if self.args.refuse_untinted_programs:
                    self.untinted_refused += 1
                    value[0] = 0
                elif value[0]:
                    self.untinted_linked += 1
                    self.untinted_linked_kinds[program] = kind
        self.proc_wrappers[b"glGetProgramiv"] = self.callback(
            None, [U, U, C.POINTER(I)], get_program)
        use = self.egl.gl("glUseProgram", None, U)
        def use_program(program):
            self.program_in_use = program
            use(program)
        self.proc_wrappers[b"glUseProgram"] = self.callback(None, [U], use_program)
        draw = self.egl.gl("glDrawElements", None, U, I, U, P)
        def draw_elements(*values):
            if self.program_in_use in self.untinted_linked_kinds:
                self.untinted_kinds.add(self.untinted_linked_kinds[self.program_in_use])
            draw(*values)
        self.proc_wrappers[b"glDrawElements"] = self.callback(None, [U, I, U, P], draw_elements)
        # Under --refuse-offscreen-wider-than, a framebuffer whose texture the
        # core just allocated wider than that is incomplete, unless the
        # allocation already ran out of memory (see `upload`).
        framebuffer_status = self.egl.gl("glCheckFramebufferStatus", U, U)
        def check_framebuffer_status(target):
            status = framebuffer_status(target)
            if self.refuses_texture() and self.args.refuse_offscreen_with == "incomplete":
                self.refused_images += 1
                return 0x8CD6  # GL_FRAMEBUFFER_INCOMPLETE_ATTACHMENT
            return status
        self.proc_wrappers[b"glCheckFramebufferStatus"] = self.callback(
            U, [U], check_framebuffer_status, 0)
        driver_error = self.egl.gl("glGetError", U)
        def get_error():
            error, self.pending_error = self.pending_error, 0
            return error or driver_error()
        self.proc_wrappers[b"glGetError"] = self.callback(U, [], get_error, 0)

    def refuses_texture(self):
        """Whether the texture the core allocated last is one --refuse-offscreen-wider-than refuses."""
        limit = self.args.refuse_offscreen_wider_than
        return limit is not None and self.last_texture_width > limit

    def log(self, level, _format, message):
        # The core logs every line through "%s\n" with one string (libretro-core's Logger);
        # a fixed signature reads that variadic call on the x86-64 System V ABI.
        self.logs.append((level, message.decode(errors="replace").rstrip("\n")))

    def max_size(self):
        return self.av.geometry.max_width, self.av.geometry.max_height

    def proc(self, name):
        if name in self.proc_wrappers:
            return C.cast(self.proc_wrappers[name], P).value
        return self.egl.get_proc(name)

    def environment(self, command, data):
        command &= 0xFFFF
        if command == 14:
            hw = C.cast(data, C.POINTER(HwRender)).contents
            wanted = 2 if self.args.gles == 2 else 4
            if hw.context != wanted:
                return False
            self.hw_reset = CB(None)(hw.reset)
            self.hw_destroy = CB(None)(hw.destroy)
            hw.framebuffer = C.cast(self.get_fbo, P).value
            hw.proc = C.cast(self.get_proc, P).value
            assert hw.bottom_left, "Harness expects bottom-left GL origin"
            return True
        if command == 56:
            C.cast(data, C.POINTER(U))[0] = 2 if self.args.gles == 2 else 4
            return True
        if command == 37:  # SET_GEOMETRY
            geometry = C.cast(data, C.POINTER(Geometry)).contents
            maximum = self.max_size()
            assert geometry.width <= maximum[0] and geometry.height <= maximum[1], \
                ("Geometry beyond the announced maximum", geometry.width, geometry.height, maximum)
            if self.args.set_geometry == "reject":
                self.geometry_refusals.append((geometry.width, geometry.height))
                return False
            self.av.geometry.width, self.av.geometry.height = geometry.width, geometry.height
            self.av.geometry.aspect = geometry.aspect
            self.geometry_updates.append((geometry.width, geometry.height))
            return True
        if command == 32:  # SET_SYSTEM_AV_INFO
            info = AvInfo.from_buffer_copy(C.cast(data, C.POINTER(AvInfo)).contents)
            geometry = info.geometry
            self.av_requests.append((geometry.width, geometry.height,
                                     geometry.max_width, geometry.max_height))
            if self.args.system_av_info == "reject":
                return False
            self.av = info
            self.geometry_updates.append((geometry.width, geometry.height))
            # RetroArch 1.7.4 reinitialises its video driver inside this call:
            # the core's context is destroyed and made again, with framebuffers
            # for the new maximum, and the AV info asked again, before it returns.
            self.hw_destroy()
            self.egl.recreate()
            self.prepare_targets()
            self.hw_reset()
            reported = AvInfo()
            self.core.retro_get_system_av_info(C.byref(reported))
            assert bytes(reported.geometry) == bytes(info.geometry), "av_info does not report the request"
            return True
        if command == 15:  # GET_VARIABLE
            variable = C.cast(data, C.POINTER(Variable)).contents
            value = self.options.get(variable.key)
            if value is None:
                return False
            # Kept alive by self.options until it changes; the core copies it.
            variable.value = value
            return True
        if command == 17:  # GET_VARIABLE_UPDATE
            self.option_queries += 1
            C.cast(data, C.POINTER(B))[0] = self.options_updated
            self.options_updated = False
            return True
        if command == 27:  # GET_LOG_INTERFACE
            C.cast(data, C.POINTER(LogCallback)).contents.log = C.cast(self.log_callback, P).value
            return True
        if command == 6:
            message = C.cast(data, C.POINTER(Message)).contents
            self.messages.append(message.text.decode(errors="replace"))
            return True
        if command == 7:
            self.shutdown = True
            return True
        if command == 61:  # GET_INPUT_MAX_USERS
            C.cast(data, C.POINTER(U))[0] = 1
            return True
        if command in (10, 11, 18, 35):
            return True
        return False

    def video(self, data, width, height, pitch):
        assert data == C.c_void_p(-1).value, "Expected hardware video sentinel"
        maximum = self.max_size()
        assert 0 < width <= maximum[0] and 0 < height <= maximum[1], \
            ("Frame beyond the announced maximum", width, height, maximum)
        # A real frontend renders immediately after this callback. The core
        # must release bindings before giving control back to us.
        for parameter in (0x8B8D, 0x8894, 0x8895, 0x8069, 0x8CA6):
            value = I(-1)
            self.gl("glGetIntegerv", None, [U, C.POINTER(I)], parameter, C.byref(value))
            assert value.value == 0, f"Core left GL binding 0x{parameter:x}={value.value} at video handoff"
        if self.args.gles == 3:
            assert not self.gl("glIsEnabled", B, [U], 0x8D69), "Core retained primitive restart state"
        self.submitted = (width, height)
        self.video_count += 1

    def audio(self, data, frames):
        self.audio_frames += frames
        self.nonzero_samples += sum(data[i] != 0 for i in range(frames * 2))
        return frames

    def audio_sample(self, left, right):
        self.audio_frames += 1
        self.nonzero_samples += int(left != 0) + int(right != 0)

    def poll(self):
        self.poll_count += 1

    def input(self, port, device, index, button):
        self.input_queries += 1
        if port == 0 and device == 1:
            return (self.input_mask if button == 256 else bool(self.input_mask & (1 << button)))
        return 0

    def framebuffer(self):
        self.framebuffer_queries += 1
        self.framebuffers.append(self.current_fbo)
        return self.current_fbo

    def gl(self, name, result, arguments, *values):
        return self.egl.gl(name, result, *arguments)(*values)

    def prepare_targets(self):
        # Framebuffers of the announced maximum, as a frontend allocates. The
        # pbuffer itself (framebuffer zero) is one only when it is that large.
        width = height = 1 << (max(self.max_size()) - 1).bit_length()
        self.targets = [0] if self.egl.width >= width and self.egl.height >= height else []
        self.zero_offered |= bool(self.targets)
        self.current_fbo = self.targets[0] if self.targets else None
        self.junk_buffer = U()
        self.gl("glGenBuffers", None, [I, C.POINTER(U)], 1, C.byref(self.junk_buffer))
        self.gl("glBindBuffer", None, [U, U], 0x8892, self.junk_buffer.value)
        self.gl("glBufferData", None, [U, C.c_ssize_t, P, U], 0x8892, 64, None, 0x88E4)
        if self.args.gles == 3:
            self.junk_vao, self.junk_sampler = U(), U()
            self.gl("glGenVertexArrays", None, [I, C.POINTER(U)], 1, C.byref(self.junk_vao))
            self.gl("glGenSamplers", None, [I, C.POINTER(U)], 1, C.byref(self.junk_sampler))
        for _ in range(2):
            texture, framebuffer = U(), U()
            self.gl("glGenTextures", None, [I, C.POINTER(U)], 1, C.byref(texture))
            self.gl("glBindTexture", None, [U, U], 0x0DE1, texture.value)
            for key in (0x2801, 0x2800):
                self.gl("glTexParameteri", None, [U, U, I], 0x0DE1, key, 0x2600)
            self.gl("glTexImage2D", None, [U, I, I, I, I, I, U, U, P],
                    0x0DE1, 0, 0x1908, width, height, 0, 0x1908, 0x1401, None)
            self.gl("glGenFramebuffers", None, [I, C.POINTER(U)], 1, C.byref(framebuffer))
            self.gl("glBindFramebuffer", None, [U, U], 0x8D40, framebuffer.value)
            self.gl("glFramebufferTexture2D", None, [U, U, U, U, I], 0x8D40, 0x8CE0, 0x0DE1, texture.value, 0)
            assert self.gl("glCheckFramebufferStatus", U, [U], 0x8D40) == 0x8CD5
            self.targets.append(framebuffer.value)
        if self.current_fbo is None:
            self.current_fbo = self.targets[0]
        self.check()

    def contaminate(self):
        if self.args.gles == 3:
            # The core uses VAO0. Poison its divisors before selecting a
            # different frontend VAO; restoring pointers alone is insufficient.
            self.gl("glBindVertexArray", None, [U], 0)
        if self.divisor_entry:
            for location in range(4):
                self.gl(self.divisor_entry, None, [U, U], location, 1)
        if self.args.gles == 3:
            self.gl("glBindVertexArray", None, [U], self.junk_vao.value)
            self.gl("glBindSampler", None, [U, U], 0, self.junk_sampler.value)
            self.gl("glBindBuffer", None, [U, U], 0x88EC, self.junk_buffer.value)  # unpack PBO
        self.gl("glBindBuffer", None, [U, U], 0x8892, self.junk_buffer.value)
        self.gl("glBindBuffer", None, [U, U], 0x8893, self.junk_buffer.value)
        for location in range(5):
            self.gl("glDisableVertexAttribArray", None, [U], location)
            self.gl("glVertexAttribPointer", None, [U, I, U, B, I, P], location, 2, 0x1406, False, 8, None)
        self.gl("glBindFramebuffer", None, [U, U], 0x8D40, 0)
        self.gl("glUseProgram", None, [U], 0)
        self.gl("glActiveTexture", None, [U], 0x84C0)
        self.gl("glBindTexture", None, [U, U], 0x0DE1, 0)
        self.gl("glActiveTexture", None, [U], 0x84C1)
        self.gl("glEnable", None, [U], 0x0C11)
        self.gl("glScissor", None, [I, I, I, I], 0, 0, 0, 0)
        self.gl("glColorMask", None, [B, B, B, B], False, False, False, False)
        self.gl("glEnable", None, [U], 0x0B90)  # stencil test
        self.gl("glEnable", None, [U], 0x0B71)  # depth test
        self.gl("glDisable", None, [U], 0x0BE2)  # blending
        self.gl("glPixelStorei", None, [U, I], 0x0CF5, 8)
        if self.unpack_subimage:
            for parameter, value in ((0x0CF2, 17), (0x0CF3, 1), (0x0CF4, 2)):
                self.gl("glPixelStorei", None, [U, I], parameter, value)
        if self.args.gles == 3:
            self.gl("glEnable", None, [U], 0x8C89)  # rasterizer discard
            self.gl("glEnable", None, [U], 0x8D69)  # fixed-index primitive restart
        self.check()

    def check(self):
        assert not self.errors, self.errors
        assert not self.shutdown, f"Core requested shutdown: {self.messages}"
        error = self.gl("glGetError", U, [])
        assert error == 0, f"GL error 0x{error:04x}: {self.messages}"

    def frame(self, contaminated=False):
        self.current_fbo = self.targets[self.video_count % len(self.targets)]
        if contaminated:
            self.contaminate()
        previous = self.video_count
        self.core.retro_run()
        self.check()
        self.assert_program_released()
        assert self.video_count == previous + 1, "Core did not submit exactly one video frame"

    def assert_program_released(self):
        value = I(-1)
        self.gl("glGetIntegerv", None, [U, C.POINTER(I)], 0x8B8D, C.byref(value))
        assert value.value == 0, "Core left its shader bound after a callback returned"

    def pixels(self):
        assert self.submitted
        return self.read(0, 0, *self.submitted)

    def read(self, x, y, width, height):
        """Pixels of the framebuffer drawn last, counted from its bottom left."""
        self.gl("glBindFramebuffer", None, [U, U], 0x8D40, self.current_fbo)
        self.gl("glPixelStorei", None, [U, I], 0x0D05, 1)
        data = (C.c_ubyte * (width * height * 4))()
        self.gl("glReadPixels", None, [I, I, I, I, U, U, P], x, y, width, height, 0x1908, 0x1401, data)
        self.check()
        return bytes(data)

    def assert_edges_repeated(self):
        """The column past the frame's right edge and the row past its top repeat the edges."""
        width, height = self.submitted
        side = 1 << (max(self.max_size()) - 1).bit_length()
        for edge, inside, outside in (("right", (width - 1, 0, 1, height), (width, 0, 1, height)),
                                      ("top", (0, height - 1, width, 1), (0, height, width, 1))):
            if (width if edge == "right" else height) == side:
                continue  # The framebuffer ends here too: nothing can be drawn past it.
            kept, past = self.read(*inside), self.read(*outside)
            different = sum(kept[i:i+4] != past[i:i+4] for i in range(0, len(kept), 4))
            assert not different, \
                f"{different} of {len(kept) // 4} pixels past the {edge} edge of a {width}x{height} frame differ from it"

    def capture(self, name):
        pixels = self.pixels()
        self.assert_edges_repeated()
        width, height = self.submitted
        rows = [pixels[y*width*4:(y+1)*width*4] for y in reversed(range(height))]
        rgb = bytes(channel for row in rows for i, channel in enumerate(row) if i % 4 != 3)
        (self.output / f"{name}.ppm").write_bytes(f"P6\n{width} {height}\n255\n".encode() + rgb)
        self.snapshots[name] = hashlib.sha256(pixels).hexdigest()
        return pixels

    def pixel(self, pixels, x, y):
        """The color at x, y of the frame last submitted, counted from its top left."""
        width, height = self.submitted
        offset = ((height - 1 - y) * width + x) * 4
        return tuple(pixels[offset:offset+3])

    def assert_fixture(self, pixels, sprite_x=16, green=False, resets=0):
        width, height = self.submitted
        assert (width, height) == (320, 180), "Host conformance geometry changed"
        def sample(x, y):
            offset = ((height - 1 - y) * width + x) * 4
            return tuple(pixels[offset:offset+3])
        sprite_color = (0, 255, 0) if green else (255, 0, 0)
        assert sample(sprite_x + 2, 42) == sprite_color, "Missing NPOT sprite or lost gameplay color"
        assert sample(sprite_x + 23, 79) == sprite_color, "NPOT sprite extent/sampling mismatch"
        assert sample(105, 45) == (0, 255, 0), "Indexed mesh is missing"
        assert sample(17 + 16 * resets, 121) == (0, 0, 255), "Graphics reset callback/state was not preserved"
        assert sample(250, 100) == (0, 0, 0), "Unexpected background/clear output"
        # Without them, a core that repeats neither edge would pass `assert_edges_repeated`.
        assert sample(250, 0) == (255, 255, 0), "Nothing is drawn at the top edge"
        assert sample(319, 45) == (0, 255, 255), "Nothing is drawn at the right edge"

    def assert_sampling(self, pixels):
        """Premultiplied texels draw as straight ones do, and linear repeats blend across their edges.

        The fixture's quarter-red squares come in pairs, straight above and premultiplied below, under
        tint alphas 0.5, 1, 2 and 8, a tint alpha of 2 with a green flash, and a layer alpha of 2: the
        color is the straight color times the combined alpha, which stops at 1. Its strips repeat
        twice across meshes, with linear filtering; a pixel beside a repeat's edge blends the strip's
        last texel with its first, as repeating hardware would, even in a strip as wide as the
        largest texture; one that repeats across only keeps its top and bottom rows to themselves."""
        width, height = self.submitted
        def sample(x, y):
            offset = ((height - 1 - y) * width + x) * 4
            return tuple(pixels[offset:offset+3])
        def near(actual, expected, tolerance):
            return all(abs(a - e) <= tolerance for a, e in zip(actual, expected))
        quarter = 64 / 255
        cases = [(alpha, 0.0) for alpha in (0.5, 1.0, 2.0, 8.0)] + [(2.0, 0.25), (2.0, 0.0)]
        for index, (alpha, green) in enumerate(cases):
            combined = min(quarter * alpha, 1.0)
            expected = (round(255 * combined), round(255 * green * combined), 0)
            x = 150 + 12 * index + 4
            straight, premultiplied = sample(x, 150), sample(x, 162)
            assert near(straight, expected, 1), ("straight", index, straight, expected)
            assert near(premultiplied, expected, 1), ("premultiplied", index, premultiplied, expected)
        red, green, blue = (255, 0, 0), (0, 255, 0), (0, 0, 255)
        for left, strip_width, texels in ((150, 32, [red, blue]), (190, 48, [red, green, blue]),
                                          (250, 48, [red, green, blue])):
            count = len(texels)
            half = strip_width // 2
            for column in (left, left + 1, left + half - 2, left + half - 1, left + half,
                           left + half + 1, left + strip_width - 1):
                u = (column + 0.5 - left) / strip_width * 2
                position = (u - math.floor(u)) * count - 0.5
                first = math.floor(position)
                weight = position - first
                before, after = texels[first % count], texels[(first + 1) % count]
                expected = tuple(round(b * (1 - weight) + a * weight) for b, a in zip(before, after))
                actual = sample(column, 174)
                assert near(actual, expected, 3), ("repeat", left, column, actual, expected)
        # Red and blue over green and green, repeating across and clamped down, 16 by 8 pixels at
        # 300,170: the top and bottom rows show their own texels alone, as clamping does, where
        # repeating down would blend each with the other.
        texels = [[red, blue], [green, green]]
        for column in (300, 303, 307, 308, 315):
            for row in (170, 171, 173, 174, 176, 177):
                u = (column + 0.5 - 300) / 16 * 2
                across = (u - math.floor(u)) * 2 - 0.5
                down = min(max((row + 0.5 - 170) / 8, 0.0), 1.0) * 2 - 0.5
                left, top = math.floor(across), math.floor(down)
                weight_across, weight_down = across - left, down - top
                def texel(x, y):
                    return texels[min(max(y, 0), 1)][x % 2]
                def blend(a, b, weight):
                    return tuple(p * (1 - weight) + q * weight for p, q in zip(a, b))
                expected = tuple(round(channel) for channel in blend(
                    blend(texel(left, top), texel(left + 1, top), weight_across),
                    blend(texel(left, top + 1), texel(left + 1, top + 1), weight_across), weight_down))
                actual = sample(column, row)
                assert near(actual, expected, 3), ("clamped repeat", column, row, actual, expected)
        # A strip as wide as the largest texture, its first texel red, its last blue and the rest
        # green, 32 by 8 pixels at 150,100, showing two texels either side of its repeat's edge.
        # With no room for a border, the shader blends the last texel with the first, as repeating
        # hardware would, where clamping would show blue alone, then red alone.
        def seam_texel(index):
            return blue if index == -1 else red if index == 0 else green
        for column in (150, 154, 158, 162, 163, 164, 165, 166, 167, 170, 174, 181):
            position = -2 + (column + 0.5 - 150) / 32 * 4 - 0.5
            first = math.floor(position)
            weight = position - first
            before, after = seam_texel(first), seam_texel(first + 1)
            expected = tuple(round(b * (1 - weight) + a * weight) for b, a in zip(before, after))
            for row in (100, 104, 107):
                actual = sample(column, row)
                assert near(actual, expected, 3), ("seam", column, row, actual, expected)

    def assert_retained_frames(self):
        """ClearMode::Never keeps the sprite's trail across rotating, contaminated frontend FBOs."""
        width, height = self.submitted
        def sample(pixels, x, y):
            offset = ((height - 1 - y) * width + x) * 4
            return tuple(pixels[offset:offset+3])
        trail_x = 20  # inside the sprite at x=16, left of it once it has moved 30 pixels
        self.input_mask = 1 << 9  # RetroPad X is engine PlayerButton::Y: stop clearing
        self.frame()
        self.input_mask = 1 << 7  # RetroPad Right moves the sprite one pixel a frame
        for _ in range(30):
            self.frame(contaminated=True)
        self.input_mask = 0
        trail = self.capture("retained-trail")
        assert sample(trail, trail_x, 42) == (255, 0, 0), "ClearMode::Never lost the frame before"
        assert sample(trail, 46 + 2, 42) == (255, 0, 0), "Moved sprite is missing"
        assert sample(trail, 250, 100) == (0, 0, 0), "Uncovered pixels changed while not clearing"
        self.input_mask = 1 << 9  # clear again
        self.frame()
        self.input_mask = 0
        self.frame(contaminated=True)
        cleared = self.capture("retained-cleared")
        assert sample(cleared, trail_x, 42) == (0, 0, 0), "ClearMode::Always kept the trail"
        assert sample(cleared, 46 + 2, 42) == (255, 0, 0), "Moved sprite is missing after clearing"
        # Stop clearing again: the cleared frames went straight to the
        # frontend, so the kept image must start again, without the old trail.
        self.input_mask = 1 << 9
        self.frame(contaminated=True)
        self.input_mask = 0
        self.frame(contaminated=True)
        again = self.capture("retained-again")
        assert sample(again, trail_x, 42) == (0, 0, 0), "A stale kept image came back after Always frames"
        assert sample(again, 46 + 2, 42) == (255, 0, 0), "Moved sprite is missing when not clearing again"
        self.input_mask = 1 << 9  # leave the fixture clearing, as it started
        self.frame()
        self.input_mask = 0

    def assert_present_color(self):
        """A present color halves what is shown on rotating, contaminated frontend FBOs, then goes away."""
        width, height = self.submitted
        def sample(pixels, x, y):
            offset = ((height - 1 - y) * width + x) * 4
            return tuple(pixels[offset:offset+3])
        def near(actual, expected):
            return all(abs(a - e) <= 1 for a, e in zip(actual, expected))
        sprite = (46 + 2, 42)  # where assert_retained_frames left the red sprite
        self.input_mask = 1 << 1  # RetroPad Y is engine PlayerButton::X: halve the shown picture
        self.frame()
        self.input_mask = 0
        self.frame(contaminated=True)
        halved = self.capture("present-color")
        assert near(sample(halved, *sprite), (128, 0, 0)), "Present color did not halve the sprite"
        assert sample(halved, 250, 100) == (0, 0, 0), "Present color changed the black clear"
        self.input_mask = 1 << 1  # back to the identity
        self.frame()
        self.input_mask = 0
        self.frame(contaminated=True)
        undone = self.capture("present-color-undone")
        assert sample(undone, *sprite) == (255, 0, 0), "Identity present color did not show the sprite as drawn"

    def assert_growth(self):
        """A resize past the announced maximum asks once for more, and draws at the new size next.

        The frame that asked was drawn within the old maximum (320x180), a 400x200 scene fitted to
        320x160; the frontend then destroyed and made the context again inside the request."""
        assert self.av_requests == [(400, 200, 400, 200)], self.av_requests
        assert self.geometry_updates[-2:] == [(320, 160), (400, 200)], self.geometry_updates
        self.frame(contaminated=True)
        assert self.submitted == (400, 200), self.submitted
        grown = self.capture("grown")
        assert self.pixel(grown, 19 + 2, 42) == GREEN, "Sprite missing after the frame grew"
        assert self.pixel(grown, 105, 45) == GREEN, "Indexed mesh missing after the frame grew"
        assert self.pixel(grown, 390, 190) == BLACK, "The grown frame's new area is not cleared"
        self.frame()
        assert len(self.av_requests) == 1, "The context reset the request caused asked again"

    def run_output_scenario(self):
        """One output-size check (ADR 0100) on the host conformance fixture, by name."""
        self.logs_before = len(self.logs)
        getattr(self, "scenario_" + self.args.output_scenario.replace("-", "_"))()
        assert not self.errors, self.errors
        report = dict(api="GLES" + str(self.args.gles), scenario=self.args.output_scenario,
                      screen=self.args.screen, announced_at_load=self.announced,
                      geometry_updates=self.geometry_updates, system_av_info_requests=self.av_requests,
                      captures=self.snapshots, frames=self.video_count,
                      **getattr(self, "report_extra", {}))
        self.hw_destroy()
        self.core.retro_unload_game()
        self.core.retro_deinit()
        (self.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
        print(json.dumps(report, indent=2))

    def set_option(self, key, value):
        """Change a core option while the game runs, as a frontend's menu does."""
        self.options[key.encode()] = value.encode()
        self.options_updated = True

    def scene_lines(self):
        """What the core said of how its scenes are drawn, since the scenario began."""
        return [text for _, text in self.logs[self.logs_before:] if "the scene is drawn" in text]

    def scenario_output_quality(self):
        """Output quality (ADR 0101): the scene drawn at the frame's size (Fast), or larger and
        scaled down to it (Smooth, Sharp), changed while the game runs, then through a lost
        context and a controlled reset. The frame handed over never changes size.

        Run with --screen smaller than the game, on a desktop (the game's size is announced at
        load), with a core whose picture holds still without input, such as the host
        conformance fixture; --moving-picture runs it on any other, checking what the core says
        and the images it makes, not what it draws. Each new scene size makes a new image while
        the game runs. Under --refuse-offscreen-wider-than below a scene's width, the core warns
        once, draws that scene as Fast does, and says so."""
        logical = self.announced
        assert self.egl.width < logical[0] or self.egl.height < logical[1], \
            "Run with --screen smaller than the game"
        def settle():
            for _ in range(3):
                self.frame(contaminated=True)
        def expected_scene(quality, frame):
            factor = {"fast": None, "smooth": 1.5, "sharp": 2.0}[quality]
            if factor is None or (frame[0] >= logical[0] and frame[1] >= logical[1]):
                return None
            # Rounded half away from zero, as the core rounds.
            scene = tuple(min(max(math.floor(side * factor + 0.5), side), limit)
                          for side, limit in zip(frame, logical))
            return None if scene == tuple(frame) else scene
        refusing = self.args.refuse_offscreen_wider_than is not None
        moving = self.args.moving_picture
        def drawn_scene(quality, frame):
            """The scene the core draws: the one asked for, unless its image is refused."""
            scene = expected_scene(quality, frame)
            if refusing and scene is not None and scene[0] > self.args.refuse_offscreen_wider_than:
                return None
            return scene
        def drawn_scene_of(scene):
            return None if refusing and scene[0] > self.args.refuse_offscreen_wider_than else scene
        def described(quality, frame, scene):
            label = quality.capitalize()
            if scene is None:
                return f"the scene is drawn at the frame's size, {frame[0]}x{frame[1]} (Output quality {label})"
            return (f"the scene is drawn at {scene[0]}x{scene[1]} and scaled down to the "
                    f"{frame[0]}x{frame[1]} frame (Output quality {label})")
        settle()
        frame = self.submitted
        assert frame[0] < logical[0] or frame[1] < logical[1], \
            ("The frame is not smaller than the game", frame, logical)
        captures, scenes = {}, {}
        sequence = ("fast", "smooth", "sharp", "fast", "smooth")
        # The image the core holds: the default Smooth's, made while settling.
        # It stays while Fast draws straight to the frame.
        held = drawn_scene("smooth", frame)
        for step, quality in enumerate(sequence):
            allocated_before = len(self.allocated_textures)
            self.set_option("rge_output_quality", quality)
            settle()
            assert self.submitted == frame, ("The frame changed size with the quality", self.submitted)
            scene = drawn_scene(quality, frame)
            scenes[quality] = scene
            line = self.scene_lines()[-1]
            assert line.endswith(described(quality, frame, scene)), (line, scene)
            if scene is not None and scene != held:
                made = self.allocated_textures[allocated_before:]
                assert scene in made, ("No image made for the new scene size", scene, made)
                held = scene
            pixels = self.capture(f"quality-{step}-{quality}")
            if quality in captures and not moving:
                assert pixels == captures[quality], f"{quality} drew another picture the second time"
            captures[quality] = pixels
        # Said once a change, whatever the frames between.
        changes = 1 + len(sequence)
        assert len(self.scene_lines()) == changes, self.scene_lines()
        refused_scenes = {scene for scene in (expected_scene(q, frame) for q in sequence)
                          if scene is not None and drawn_scene_of(scene) is None} \
            if refusing else set()
        if moving:
            pass
        elif refusing and not any(scenes.values()):
            assert captures["smooth"] == captures["fast"] == captures["sharp"], \
                "A refused scene image did not draw as Fast"
        elif not refusing:
            assert captures["smooth"] != captures["fast"], "Smooth drew what Fast does"
            same = scenes["smooth"] == scenes["sharp"]
            assert (captures["smooth"] == captures["sharp"]) == same, \
                ("Sharp and Smooth scenes", scenes["smooth"], scenes["sharp"])
        if refusing:
            # Each refused size once in this context: a smaller one may still be tried.
            refusals = [text for _, text in self.logs[self.logs_before:]
                        if "larger than the output; scenes that large" in text]
            assert len(refusals) == len(refused_scenes) == self.refused_images, \
                (refusals, refused_scenes, self.refused_images)
        refused_before_resets = self.refused_images
        # A context lost without a destroy, then a controlled destroy: the
        # scene image is made again in the new context, and the picture comes
        # back. The fixture moves a marker on each graphics reset, so the
        # picture matches the one before but there, and Smooth still draws
        # other than Fast afterwards.
        def changed_pixels(first, second):
            return sum(first[i:i+3] != second[i:i+3] for i in range(0, len(first), 4))
        before = captures["smooth"]
        for name, lost in (("loss-reset", True), ("controlled-reset", False)):
            if not lost:
                self.hw_destroy()
            self.egl.recreate()
            self.prepare_targets()
            self.hw_reset()
            settle()
            assert self.submitted == frame, self.submitted
            restored = self.capture(f"quality-{name}")
            if moving:
                colors = {restored[i:i+3] for i in range(0, len(restored), 4)}
                assert len(colors) > 16, f"The picture did not come back after a {name}"
            else:
                changed = changed_pixels(restored, before)
                assert 0 < changed < frame[0] * frame[1] // 50, \
                    (f"The picture did not come back after a {name}", changed)
            self.set_option("rge_output_quality", "fast")
            settle()
            fast = self.capture(f"quality-{name}-fast")
            self.set_option("rge_output_quality", "smooth")
            settle()
            if not moving:
                assert self.capture(f"quality-{name}-smooth") == restored, \
                    f"Smooth drew another picture after a {name}"
                assert (fast == restored) == (scenes["smooth"] is None), \
                    f"Smooth and Fast after a {name}"
            before = restored
        # Each reset switched to Fast and back.
        assert len(self.scene_lines()) == changes + 4, self.scene_lines()
        if refusing:
            # A new context tries Smooth's image again, and is refused again
            # if it was before.
            again = 2 if expected_scene("smooth", frame) in refused_scenes else 0
            assert self.refused_images == refused_before_resets + again, self.refused_images
        assert self.option_queries >= self.video_count, "The core does not ask for option changes"
        self.report_extra = dict(frame=frame, logical=logical, scenes=scenes,
                                 scene_lines=self.scene_lines(),
                                 refused_images=self.refused_images)

    def scenario_small_screen(self):
        """Auto on a screen smaller than the game: the frame is the screen's size, by SET_GEOMETRY alone.

        Run with --screen 240x135: three quarters of the 320x180 fixture each way. The default
        Output quality, Smooth, draws its scene at the fixture's own 320x180 (ADR 0101)."""
        assert (self.egl.width, self.egl.height) == (240, 135), "Run with --screen 240x135"
        # Also on ARM, where Auto starts small: a game within 512 announces itself.
        assert self.announced == (320, 180), ("Auto starts at a game's size within 512", self.announced)
        self.frame()
        assert self.submitted == (240, 135), self.submitted
        assert self.geometry_updates == [(240, 135)], self.geometry_updates
        assert abs(self.av.geometry.aspect - 320 / 180) < 1e-6, "Aspect is not the game's"
        for _ in range(3):
            self.frame(contaminated=True)
        assert self.geometry_updates == [(240, 135)], "A frame announced again with nothing changed"
        small = self.capture("small-screen")
        # The red sprite covers 16..40 x 40..80 and the mesh 100..132 x 40..72, in logical pixels.
        assert self.pixel(small, 18, 45) == RED, "Sprite missing at the screen's size"
        assert self.pixel(small, 85, 40) == GREEN, "Indexed mesh missing at the screen's size"
        assert self.pixel(small, 200, 100) == BLACK, "Unexpected background at the screen's size"
        # ClearMode::Never at the smaller size keeps the trail of the moving sprite.
        self.input_mask = 1 << 9  # RetroPad X is engine PlayerButton::Y: stop clearing
        self.frame()
        self.input_mask = 1 << 7  # RetroPad Right moves the sprite one logical pixel a frame
        for _ in range(30):
            self.frame(contaminated=True)
        self.input_mask = 0
        trail = self.capture("small-screen-trail")
        assert self.pixel(trail, 15, 31) == RED, "ClearMode::Never lost the frame before at a capped size"
        assert self.pixel(trail, 36, 31) == RED, "Moved sprite missing at a capped size"
        assert self.pixel(trail, 200, 100) == BLACK, "Uncovered pixels changed while not clearing"
        self.input_mask = 1 << 9  # clear again
        self.frame()
        self.input_mask = 0
        self.frame(contaminated=True)
        cleared = self.capture("small-screen-cleared")
        assert self.pixel(cleared, 15, 31) == BLACK, "ClearMode::Always kept the trail at a capped size"
        # A larger logical size that the screen still caps fits the maximum: no request.
        self.input_mask = 1 << 2  # RetroPad Select resizes the fixture to 400x200
        self.frame()
        self.input_mask = 0
        self.frame(contaminated=True)
        assert self.submitted == (240, 120), self.submitted
        assert self.geometry_updates[-1] == (240, 120), self.geometry_updates
        # A context reset samples the screen again, and changes nothing.
        self.hw_destroy()
        self.egl.recreate()
        self.prepare_targets()
        self.hw_reset()
        for _ in range(3):
            self.frame(contaminated=True)
        assert self.submitted == (240, 120), self.submitted
        assert self.av_requests == [], ("Asked for more though the output fits", self.av_requests)

    def scenario_refused_growth(self):
        """A refused request keeps the frames within the old maximum, says so once, and is not asked again.

        Run with --system-av-info reject."""
        assert self.args.system_av_info == "reject", "Run with --system-av-info reject"
        self.frame()
        assert self.submitted == (320, 180), self.submitted
        self.input_mask = 1 << 2  # RetroPad Select resizes the fixture to 400x200
        self.frame()
        self.input_mask = 0
        assert self.av_requests == [(400, 200, 400, 200)], self.av_requests
        for _ in range(5):
            self.frame(contaminated=True)
        assert self.submitted == (320, 160), ("Not drawn within the maximum accepted", self.submitted)
        assert self.av_requests == [(400, 200, 400, 200)], ("Asked again after a refusal", self.av_requests)
        assert self.max_size() == (320, 180)
        reported = AvInfo()
        self.core.retro_get_system_av_info(C.byref(reported))
        assert (reported.geometry.max_width, reported.geometry.max_height) == (320, 180), \
            "av_info reports a refused maximum"
        refused = [text for _, text in self.logs[self.logs_before:] if "refused" in text]
        assert len(refused) == 1, refused
        fitted = self.capture("refused-growth")
        # The 400x200 scene at 320 / 400 = 0.8: the red sprite at logical 18, 45.
        assert self.pixel(fitted, 14, 36) == RED, "Sprite missing within the old maximum"
        assert self.pixel(fitted, 315, 155) == BLACK

    def scenario_refused_geometry(self):
        """A frontend refusing SET_GEOMETRY still gets each frame at its size, the game goes on,
        and the refusal is said once and not asked again.

        Run with --set-geometry reject --screen 240x135."""
        assert self.args.set_geometry == "reject" and (self.egl.width, self.egl.height) == (240, 135), \
            "Run with --set-geometry reject --screen 240x135"
        for _ in range(4):
            self.frame(contaminated=True)
        assert self.submitted == (240, 135), self.submitted
        assert self.geometry_refusals == [(240, 135)], self.geometry_refusals
        small = self.capture("refused-geometry")
        assert self.pixel(small, 18, 45) == RED, "Sprite missing after a refused geometry change"
        # A soft reset would announce the size again; the frontend said no.
        self.core.retro_reset()
        for _ in range(3):
            self.frame(contaminated=True)
        assert self.submitted == (240, 135), self.submitted
        assert self.geometry_refusals == [(240, 135)], ("Asked again after a refusal", self.geometry_refusals)
        refused = [text for _, text in self.logs[self.logs_before:] if "refused SET_GEOMETRY" in text]
        assert len(refused) == 1, refused
        assert not self.shutdown and self.av_requests == []

    def scenario_full_small_screen(self):
        """The output size Full keeps today's frames: the game's resolution on any screen.

        Run with --output-size full --screen 240x135."""
        assert self.args.output_size == "full", "Run with --output-size full"
        assert self.announced == (320, 180), self.announced
        for _ in range(3):
            self.frame(contaminated=True)
        assert self.submitted == (320, 180), self.submitted
        assert self.geometry_updates == [] and self.av_requests == []
        full = self.capture("full-small-screen")
        self.assert_fixture(full)
        self.assert_sampling(full)

    def run(self):
        if self.args.output_scenario:
            return self.run_output_scenario()
        self.assert_program_released()
        for _ in range(self.args.warmup):
            self.frame()
        before = self.capture("before")
        assert any(before[i] for i in range(len(before)) if i % 4 != 3), "All-black RGB output"
        if self.args.host_conformance:
            self.assert_fixture(before)
            self.assert_sampling(before)
        for _ in range(6):
            self.frame(contaminated=True)
        stable = self.capture("contaminated")
        if self.args.assert_input_change:
            assert stable == before, "Fixture changes without input; input causality cannot be established"
        self.input_mask = 1 << self.args.button
        for _ in range(4):
            self.frame(contaminated=True)
        pressed = self.capture("pressed")
        self.input_mask = 0
        if self.args.assert_input_change:
            assert pressed != stable, "RetroPad input did not change deterministic fixture output"
        if self.args.host_conformance:
            self.assert_fixture(pressed, green=True)
            self.input_mask = 1 << 7  # RetroPad Right
            for _ in range(3):
                self.frame(contaminated=True)
            moved = self.capture("moved")
            self.assert_fixture(moved, sprite_x=19, green=True)
            assert moved != pressed, "Directional input did not move the sprite"
            self.input_mask = 0
        for _ in range(3):
            self.frame()
        for resets, lost in enumerate((False, True), 1):
            before_deletions = self.deletions
            if not lost:
                self.hw_destroy()
                assert self.deletions > before_deletions, "Controlled destroy deleted no GPU resources"
                callbacks = (self.video_count, self.audio_frames, self.poll_count)
                self.core.retro_run()
                self.check()
                assert (self.video_count, self.audio_frames, self.poll_count) == callbacks, "Destroyed context continued submitting frames"
            self.egl.recreate()
            self.prepare_targets()
            before_deletions = self.deletions
            self.hw_reset()
            self.check()
            self.assert_program_released()
            assert self.deletions == before_deletions, "Reset deleted resources from the lost context"
            for _ in range(3):
                self.frame(contaminated=True)
            restored = self.capture("loss-reset" if lost else "controlled-reset")
            if self.args.host_conformance:
                self.assert_fixture(restored, sprite_x=19, green=True, resets=resets)
        if self.args.host_conformance:
            self.input_mask = 1 << 2  # RetroPad Select resizes fixture
            self.frame()
            self.input_mask = 0
            assert self.geometry_updates[-1] == (400, 200)
            self.assert_growth()
            before_deletions = self.deletions
            self.core.retro_reset()
            self.frame()
            self.assert_fixture(self.capture("soft-reset"))
            assert self.geometry_updates[-1] == (320, 180), "Soft reset did not restore frontend aspect/geometry"
            assert self.deletions > before_deletions, "Soft reset leaked live GPU objects"
            self.hw_destroy()
            self.core.retro_reset()
            callbacks = (self.video_count, self.audio_frames, self.poll_count)
            self.core.retro_run()
            self.check()
            assert (self.video_count, self.audio_frames, self.poll_count) == callbacks
            self.egl.recreate()
            self.prepare_targets()
            self.hw_reset()
            self.frame()
            self.assert_fixture(self.capture("soft-reset-after-loss"))
            self.input_mask = 1 << 3  # RetroPad Start requests a graphics reset
            before_deletions = self.deletions
            self.frame()
            self.input_mask = 0
            self.frame(contaminated=True)
            self.assert_fixture(self.capture("game-graphics-reset"), resets=1)
            assert self.deletions > before_deletions, "Game graphics reset leaked live GPU objects"
            self.assert_retained_frames()
            self.assert_present_color()
        if self.args.host_conformance:
            assert len(self.av_requests) == 1, ("A context reset or soft reset asked again", self.av_requests)
        expected_audio = int(self.video_count * self.av.timing.sample_rate / self.av.timing.fps)
        assert abs(self.audio_frames - expected_audio) <= 1, (self.audio_frames, expected_audio)
        assert self.poll_count == self.video_count, "Input was not polled once per frame"
        assert self.input_queries > 0 and self.framebuffer_queries >= self.video_count
        assert 0 in self.framebuffers or not self.zero_offered, "Framebuffer zero was offered and never drawn"
        assert len(set(self.framebuffers)) >= (3 if self.zero_offered else 2)
        if self.args.require_audio:
            assert self.nonzero_samples > 0, "No nonzero audio samples received"
        self.hw_destroy()
        self.core.retro_unload_game()
        self.core.retro_deinit()
        assert not self.errors, self.errors
        report = dict(api="GLES" + str(self.args.gles), actual_version=self.version,
                      core=str(Path(self.args.core).resolve()), frames=self.video_count,
                      audio_frames=self.audio_frames, nonzero_audio_samples=self.nonzero_samples,
                      input_polls=self.poll_count, input_queries=self.input_queries,
                      input_response_asserted=self.args.assert_input_change,
                      fixture_geometry_and_reset_asserted=self.args.host_conformance,
                      unpack_subimage_asserted=self.unpack_subimage,
                      divisor_state_asserted=self.divisor_entry,
                      framebuffer_queries=self.framebuffer_queries,
                      framebuffer_ids=sorted(set(self.framebuffers)), captures=self.snapshots,
                      controlled_reset=True, loss_without_destroy=True, messages=self.messages,
                      system_av_info_requests=self.av_requests,
                      untinted_programs_linked=self.untinted_linked,
                      untinted_program_kinds=sorted(self.untinted_kinds),
                      untinted_programs_refused=self.untinted_refused)
        (self.output / "report.json").write_text(json.dumps(report, indent=2) + "\n")
        print(json.dumps(report, indent=2))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core", required=True)
    parser.add_argument("--content", required=True)
    parser.add_argument("--gles", required=True, type=int, choices=(2, 3))
    parser.add_argument("--output", required=True)
    parser.add_argument("--warmup", type=int, default=30)
    parser.add_argument("--assert-input-change", action="store_true")
    parser.add_argument("--button", type=int, choices=range(16), default=0, help="RetroPad button ID (default B=0)")
    parser.add_argument("--require-audio", action="store_true")
    parser.add_argument("--host-conformance", action="store_true", help="Assert known fixture geometry, held-button edges, movement, reset state and audio")
    parser.add_argument("--refuse-untinted-programs", action="store_true",
                        help="Fail the link of every untinted program, so the core draws with the general ones")
    parser.add_argument("--screen", default="1920x1080",
                        help="Size of the pbuffer standing for the frontend's screen, WIDTHxHEIGHT")
    parser.add_argument("--output-size", help="Value of the core option rge_output_size (default: no option)")
    parser.add_argument("--output-quality", choices=("fast", "smooth", "sharp"),
                        help="Value of the core option rge_output_quality (default: no option)")
    parser.add_argument("--refuse-offscreen-wider-than", type=int,
                        help="Refuse offscreen images the core makes wider than this")
    parser.add_argument("--moving-picture", action="store_true",
                        help="In the output-quality scenario, the core's picture moves on its own")
    parser.add_argument("--refuse-offscreen-with", choices=("incomplete", "out-of-memory"),
                        default="incomplete",
                        help="How an image is refused: an incomplete framebuffer, or GL_OUT_OF_MEMORY "
                             "from its allocation with a complete framebuffer")
    parser.add_argument("--system-av-info", choices=("accept", "reject"), default="accept",
                        help="Answer to SET_SYSTEM_AV_INFO; accepting recreates the context inside the call")
    parser.add_argument("--set-geometry", choices=("accept", "reject"), default="accept",
                        help="Answer to SET_GEOMETRY")
    parser.add_argument("--output-scenario",
                        choices=("small-screen", "refused-growth", "refused-geometry", "full-small-screen",
                                 "output-quality"),
                        help="Run one output-size check on the host conformance fixture instead")
    args = parser.parse_args()
    if args.output_scenario:
        assert not args.host_conformance, "An output scenario runs on its own"
    if args.host_conformance:
        args.assert_input_change = args.require_audio = True
        assert args.button == 0, "Host conformance requires RetroPad B (button0)"
    os.environ["MESA_GLES_VERSION_OVERRIDE"] = f"{args.gles}.0"
    os.environ.setdefault("LIBGL_ALWAYS_SOFTWARE", "1")
    mesa_vendor = Path("/usr/share/glvnd/egl_vendor.d/50_mesa.json")
    if mesa_vendor.exists():
        os.environ.setdefault("__EGL_VENDOR_LIBRARY_FILENAMES", str(mesa_vendor))
    Frontend(args).run()


if __name__ == "__main__":
    main()
