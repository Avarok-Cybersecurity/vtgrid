"""Subclass overrides, self-call chains and instance patching (spec 03 and 04, 07).

Every handler is reached by attribute lookup, by the stream and by the screen's own methods, so
an override changes behaviour wherever pyte's would. These tests override a method and check the
effect, not only that the call happened.
"""

from __future__ import annotations

from typing import Any, Callable, Dict, Iterable, List, Tuple

import pytest

import vtgrid
from harness import Recorder

Call = Tuple[str, Tuple[Any, ...], Dict[str, Any]]


def recording(base: Any, names: Iterable[str], columns: int = 5, lines: int = 4,
              **kwargs: Any) -> Tuple[Any, List[Call]]:
    """An instance of a subclass of ``base`` that logs calls to ``names`` and calls the base."""
    log: List[Call] = []

    def make(name: str) -> Callable[..., Any]:
        def method(self: Any, *args: Any, **kw: Any) -> Any:
            log.append((name, args, kw))
            return getattr(base, name)(self, *args, **kw)

        return method

    screen = type("Recording", (base,), {n: make(n) for n in names})(columns, lines, **kwargs)
    log.clear()  # construction calls reset() and the bounds checks
    return screen, log


def test_index_calls_an_overridden_cursor_down() -> None:
    class Stuck(vtgrid.Screen):
        def cursor_down(self, count: Any = None) -> None:
            pass

    screen = Stuck(5, 4)
    vtgrid.Stream(screen).feed("\n\n")
    assert screen.cursor.y == 0  # linefeed -> index -> the override, which does not move


def test_linefeed_with_lnm_calls_an_overridden_carriage_return() -> None:
    class NoReturn(vtgrid.Screen):
        def carriage_return(self) -> None:
            pass

    screen = NoReturn(5, 4)
    stream = vtgrid.Stream(screen)
    stream.feed("\x1b[20hab\n")
    assert (screen.cursor.x, screen.cursor.y) == (2, 1)
    stream.feed("\r")  # the stream calls the override too
    assert screen.cursor.x == 2


def test_cursor_forward_calls_an_overridden_ensure_hbounds() -> None:
    class Unbounded(vtgrid.Screen):
        def ensure_hbounds(self) -> None:
            pass

    screen = Unbounded(5, 4)
    vtgrid.Stream(screen).feed("\x1b[100C")
    assert screen.cursor.x == 100


def test_replies_reach_an_overridden_write_process_input() -> None:
    screen, log = recording(vtgrid.Screen, ["write_process_input"])
    vtgrid.Stream(screen).feed("ab\x1b[6n\x1b[c\x1b[5n\x1b[?c\x1b[1c")
    assert log == [("write_process_input", ("\x1b[1;3R",), {}),
                   ("write_process_input", ("\x1b[?6c",), {}),
                   ("write_process_input", ("\x1b[0n",), {})]


def test_set_mode_side_effects_in_fixed_order() -> None:
    names = ["resize", "erase_in_display", "cursor_position", "select_graphic_rendition"]
    screen, log = recording(vtgrid.Screen, names)
    screen.set_mode(4, 20, 3, 5, 6, private=True)
    assert log == [("resize", (), {"columns": 132}), ("erase_in_display", (2,), {}),
                   ("cursor_position", (), {}), ("cursor_position", (), {}),
                   ("select_graphic_rendition", (7,), {})]
    assert screen.columns == 132 and screen.saved_columns == 5


def test_self_calls_pass_the_specified_arguments() -> None:
    screen, log = recording(vtgrid.Screen, ["cursor_back", "erase_in_line", "reset_mode",
                                            "cursor_position", "cursor_down", "carriage_return"])
    stream = vtgrid.Stream(screen)
    stream.feed("ab\x08")
    stream.feed("\x1b[J")
    stream.feed("\x1b8")  # restore_cursor without a savepoint
    stream.feed("\x1b[2E")
    assert log == [("cursor_back", (), {}), ("erase_in_line", (0,), {}),
                   ("reset_mode", (192,), {}), ("cursor_position", (), {}),
                   ("cursor_position", (), {}), ("cursor_down", (2,), {}),
                   ("carriage_return", (), {})]


def test_resize_to_fewer_lines_chain() -> None:
    names = ["save_cursor", "cursor_position", "delete_lines", "restore_cursor", "set_margins"]
    screen, log = recording(vtgrid.Screen, names, columns=7, lines=3)
    screen.resize(2, 7)
    assert log == [("save_cursor", (), {}), ("cursor_position", (0, 0), {}),
                   ("delete_lines", (1,), {}), ("restore_cursor", (), {}), ("set_margins", (), {})]


def test_an_overridden_linefeed_sees_wraps_and_lf() -> None:
    screen, log = recording(vtgrid.Screen, ["linefeed"], columns=3, lines=3)
    vtgrid.Stream(screen).feed("abcd\n")
    assert [name for name, _, _ in log] == ["linefeed", "linefeed"]
    assert screen.display == ["abc", "d  ", "   "]


def test_handler_exception_discards_the_rest_of_the_chunk() -> None:
    class Grumpy(vtgrid.Screen):
        def bell(self, *args: Any) -> None:
            raise ValueError("no bells")

    screen = Grumpy(10, 1)
    stream = vtgrid.Stream(screen)
    with pytest.raises(ValueError, match="no bells"):
        stream.feed("a\x07b\x1b[2")
    stream.feed("Cz")
    assert screen.display == ["aCz       "]


def test_return_values_of_handlers_are_ignored() -> None:
    class Chatty(vtgrid.Screen):
        def cursor_up(self, count: Any = None) -> Any:
            super().cursor_up(count)
            return 42

    screen = Chatty(5, 4)
    vtgrid.Stream(screen).feed("\x1b[3;1H\x1b[A")
    assert screen.cursor.y == 1


def test_instance_patches_after_attach() -> None:
    screen = vtgrid.Screen(5, 4)
    stream = vtgrid.Stream(screen)
    seen = Recorder()
    screen.draw = seen.draw  # type: ignore[method-assign]
    screen.set_title = seen.set_title  # type: ignore[method-assign]
    screen.index = seen.index  # type: ignore[method-assign]
    screen.debug = seen.debug  # type: ignore[method-assign]
    stream.feed("x\x1b]2;t\x07\x1bD\x1b[S")
    # draw and set_title are looked up per dispatch; index and debug were bound at attach.
    assert seen.calls == [["draw", ["x"], {}], ["set_title", ["t"], {}]]
    assert screen.cursor.y == 1 and screen.title == ""
    stream.attach(screen)
    stream.feed("\x1bD")
    assert seen.calls[-1] == ["index", [], {}]


def test_history_hooks_see_nested_events() -> None:
    events: List[str] = []

    class Hooked(vtgrid.HistoryScreen):
        def before_event(self, event: str) -> None:
            events.append("+" + event)
            super().before_event(event)

        def after_event(self, event: str) -> None:
            events.append("-" + event)
            super().after_event(event)

    screen = Hooked(5, 4)
    events.clear()
    vtgrid.Stream(screen).feed("\n")
    assert events == ["+linefeed", "+index", "+cursor_down", "-cursor_down", "-index", "-linefeed"]


def test_history_after_event_skipped_when_the_handler_raises() -> None:
    events: List[str] = []

    class Failing(vtgrid.HistoryScreen):
        def tab(self) -> None:
            raise ValueError("no tabs")

        def after_event(self, event: str) -> None:
            events.append(event)

    screen = Failing(5, 4)
    events.clear()
    with pytest.raises(ValueError):
        vtgrid.Stream(screen).feed("\t")
    assert events == []


def test_stream_subclass_tables() -> None:
    class Custom(vtgrid.Stream):
        basic = {k: v for k, v in vtgrid.Stream.basic.items() if k != "\x07"}
        escape = {**vtgrid.Stream.escape, "Z": "bell"}
        sharp = {**vtgrid.Stream.sharp, "3": "bell"}
        csi = {**vtgrid.Stream.csi, "S": "scroll_up"}

    listener = Recorder()
    stream = Custom(listener)
    Custom.csi["T"] = "bell"  # copied at attach: no effect on this stream
    stream.feed("a\x07b\x1bZ\x1b#3\x1b[2S\x1b[T")
    assert listener.calls == [["draw", ["a\x07b"], {}], ["bell", [], {}], ["bell", [], {}],
                              ["scroll_up", [2], {}], ["debug", [0], {}]]


def test_escape_percent_calls_the_streams_own_select_other_charset() -> None:
    codes: List[str] = []

    class Watching(vtgrid.ByteStream):
        def select_other_charset(self, code: str) -> None:
            codes.append(code)
            super().select_other_charset(code)

    listener = Recorder()
    stream = Watching(listener)
    stream.feed(b"\x1b%@\x1b%x")
    assert codes == ["@", "x"] and stream.use_utf8 is False and listener.calls == []
