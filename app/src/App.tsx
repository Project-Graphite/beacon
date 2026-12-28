import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties } from 'react';
import { flushSync } from 'react-dom';
import {
  acknowledge,
  appInfo,
  cachedAppInfo,
  cachedHistory,
  cachedDetail,
  cachedHooksStatus,
  cachedOverlay,
  clearAlerts,
  closePanel,
  dismiss,
  getAlerts,
  getDetail,
  getEnded,
  getHistory,
  getOverlay,
  hooksStatus,
  initialSnapshot,
  initialUi,
  jump,
  onAlerts,
  onClosing,
  onOpened,
  onOpenSettings,
  onSettingsChanged,
  onSnapshot,
  setUiSettings,
  snooze,
  undismiss,
  unsnooze,
  type AlertEntry,
  type Opened,
  type OpenedEvent,
  type Session,
  type Snapshot,
  type UiSettings,
} from './beacon';
import { AlertsView } from './components/alerts/AlertsView';
import { EmptyState } from './components/ui/EmptyState';
import { FILTER_ID, FilterField } from './components/sessions/FilterField';
import { Header } from './components/header/Header';
import { HistoryView } from './components/history/HistoryView';
import { OutlineButton } from './components/ui/OutlineButton';
import { SessionList } from './components/sessions/SessionList';
import { SessionRow } from './components/sessions/SessionRow';
import { SessionView } from './components/sessions/SessionView';
import { SettingsView, type SettingsPart } from './components/settings/SettingsView';
import { TextButton } from './components/ui/TextButton';
import { ViewStack } from './components/ui/ViewStack';
import { RequestGate } from './hooks/useDecision.ts';
import { offsetWithin, useListMotion } from './hooks/useListMotion.ts';
import { PanelFit, usePanelHeight } from './hooks/usePanelHeight.ts';
import { settledSince, useSettled } from './hooks/useSettled.ts';
import { dayCost } from './lib/cost.ts';
import { toggleOpen } from './lib/disclosure.ts';
import { filterSessions, isFiltering } from './lib/filter.ts';
import { errorText } from './lib/format.ts';
import { HISTORY_LIMIT } from './lib/history.ts';
import { jumpReport, type JumpReport } from './lib/jump.ts';
import { decideKey, keyFocus, type FocusKind } from './lib/keys.ts';
import { flashRow } from './lib/motion.ts';
import { entryOffset } from './lib/panel.ts';
import { promptBoxId } from './lib/prompts.ts';
import { fullyShown, thumbFraction } from './lib/scroll.ts';
import { firstRequestOf, keyTarget, requestId, requestQueue, requestsOf, resolutionNotices, type ResolutionNotice } from './lib/queue.ts';
import { reuseEqual } from './lib/reuse.ts';
import {
  backgroundSessions,
  cardId,
  crossedOff,
  findSession,
  groupSessions,
  inBackground,
  sessionTabs,
  sessionTitle,
  type GroupEntries,
} from './lib/sessions.ts';

const NOTICE_MS = 4000;
const TOAST_MS = 6000;
const SCROLL_IDLE_MS = 800;
const PRELOAD_WAIT_MS = 150;
const DETAIL_PREFIX = 'detail:';
const NO_SESSIONS: Session[] = [];

const whenLoaded = (loading: Promise<unknown>) =>
  Promise.race([loading.catch(() => null), new Promise((ready) => window.setTimeout(ready, PRELOAD_WAIT_MS))]);

const focusKind = (target: EventTarget | null): FocusKind =>
  target instanceof HTMLTextAreaElement ||
  target instanceof HTMLSelectElement ||
  (target instanceof HTMLInputElement && target.type !== 'radio' && target.type !== 'checkbox')
    ? 'text'
    : target instanceof HTMLInputElement
      ? 'choice'
      : target instanceof HTMLButtonElement
        ? 'button'
        : target === document.body
          ? 'body'
          : 'other';

export function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(initialSnapshot);
  const [opened, setOpened] = useState<Opened | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [openId, setOpenId] = useState<string | null>(null);
  const [endedOpen, setEndedOpen] = useState(false);
  const [backgroundOpen, setBackgroundOpen] = useState(false);
  const [endedList, setEndedList] = useState<Session[] | null>(null);
  const [crossedOpen, setCrossedOpen] = useState(false);
  const [listening, setListening] = useState(false);
  const [chosenRequestId, setChosenRequestId] = useState<number | null>(null);
  const [notices, setNotices] = useState<ResolutionNotice[]>([]);
  const [arrival, setArrival] = useState<{ id: number; text: string } | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [alertsOpen, setAlertsOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [alerts, setAlerts] = useState<AlertEntry[] | null>(null);
  const [ui, setUi] = useState<UiSettings>(initialUi);
  const [closing, setClosing] = useState(false);
  const [viewReset, setViewReset] = useState(0);
  const [filterOpen, setFilterOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [moreOpen, setMoreOpen] = useState<string[]>([]);
  const [settingsParts, setSettingsParts] = useState<SettingsPart[]>([]);
  const [toast, setToast] = useState<{ subject: string; message: string; undoIds: string[] | null } | null>(null);
  const toastTimer = useRef(0);
  const onKey = useRef<((event: KeyboardEvent) => void) | null>(null);
  const groupEntries = useRef<GroupEntries>(new Map());
  const panel = useRef<HTMLElement>(null);
  const scrollArea = useRef<HTMLDivElement>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const ghosts = useRef<HTMLDivElement>(null);
  const shown = useRef(false);
  const pendingIds = useRef<number[]>([]);
  const requestKeys = useRef(new Map<number, (key: string) => void>());
  const requestPlaces = useRef(new Map<number, { top: number; at: number }>());
  const nextJumpNoticeId = useRef(-1);
  const opening = useRef<string | null>(null);
  const shownView = useRef('list');

  useEffect(() => () => window.clearTimeout(toastTimer.current), []);

  const fail = useCallback((error: unknown) => setFailure(errorText(error)), []);

  const run = useCallback(
    (action: Promise<unknown>) => {
      action.then(() => setFailure(null), fail);
    },
    [fail],
  );

  const fit = usePanelHeight(panel, scroller, content, listening, fail);

  const showNotices = useCallback((fresh: ResolutionNotice[]) => {
    setNotices((current) => [...current, ...fresh]);
    window.setTimeout(() => setNotices((current) => current.filter((notice) => !fresh.includes(notice))), NOTICE_MS);
  }, []);

  useEffect(() => {
    const receive = (next: Snapshot | null) => {
      if (next) {
        const fresh = shown.current ? resolutionNotices(pendingIds.current, next.pending, next.resolved) : [];
        const arrived = shown.current ? next.pending.filter((request) => !pendingIds.current.includes(request.id)) : [];
        pendingIds.current = next.pending.map((request) => request.id);
        if (fresh.length > 0) showNotices(fresh);
        if (arrived.length > 0) {
          setArrival({
            id: arrived[0].id,
            text: arrived
              .map((request) => {
                const session = next.sessions.find((each) => each.session_id === request.session_id);
                return `New request from ${session ? sessionTitle(session) : request.session_id.slice(0, 8)}`;
              })
              .join('. '),
          });
        }
      }
      setSnapshot((previous) =>
        previous && next
          ? {
              ...next,
              sessions: reuseEqual(previous.sessions, next.sessions, (session) => session.session_id),
              pending: reuseEqual(previous.pending, next.pending, (request) => request.id),
            }
          : next,
      );
    };
    const open = ({ opened: next, snapshot: latest, ui: settings }: OpenedEvent) => {
      receive(latest);
      setUi(settings);
      if (!shown.current) {
        opening.current = null;
        setOpenId(null);
        setSettingsOpen(false);
        setAlertsOpen(false);
        setHistoryOpen(false);
        if (shownView.current !== 'list') setViewReset((count) => count + 1);
      }
      shown.current = true;
      setClosing(false);
      setOpened(next);
    };
    const close = () => {
      shown.current = false;
      setClosing(true);
    };
    const subscriptions = Promise.all([onSnapshot(receive), onOpened(open), onClosing(close)]);
    run(subscriptions.then(() => setListening(true)));
    return () => {
      void subscriptions.then((unlisteners) => unlisteners.forEach((unlisten) => unlisten()));
    };
  }, [run, showNotices]);

  useEffect(() => {
    const [area, list, inner] = [scrollArea.current, scroller.current, content.current];
    if (!area || !list || !inner) return;
    const observer = new ResizeObserver(() => {
      area.style.setProperty('--thumb', String(thumbFraction(list.clientHeight, inner.offsetHeight)));
      area.toggleAttribute('data-overflowing', inner.offsetHeight > list.clientHeight);
    });
    let idle = 0;
    const startScrolling = () => {
      window.clearTimeout(idle);
      area.toggleAttribute('data-scrolling', true);
    };
    const stopScrolling = () => {
      idle = window.setTimeout(() => area.toggleAttribute('data-scrolling', false), SCROLL_IDLE_MS);
    };
    observer.observe(list);
    observer.observe(inner);
    list.addEventListener('scroll', startScrolling);
    list.addEventListener('scrollend', stopScrolling);
    return () => {
      observer.disconnect();
      window.clearTimeout(idle);
      list.removeEventListener('scroll', startScrolling);
      list.removeEventListener('scrollend', stopScrolling);
    };
  }, []);

  const sessions = snapshot?.sessions ?? NO_SESSIONS;
  const filtering = isFiltering(query);
  const foreground = useMemo(() => sessions.filter((session) => !inBackground(session)), [sessions]);
  const { groups: allGroups, ended: recentlyEnded } = useMemo(() => groupSessions(foreground, groupEntries.current), [foreground]);
  const groups = useMemo(
    () => allGroups.map((group) => ({ ...group, sessions: filterSessions(group.sessions, query) })).filter((group) => group.sessions.length > 0),
    [allGroups, query],
  );
  const allEnded = useMemo(() => {
    if (!endedList) return recentlyEnded;
    const latestIds = new Set(sessions.map((session) => session.session_id));
    return [...recentlyEnded, ...endedList.filter((session) => !session.dismissed && !latestIds.has(session.session_id))];
  }, [endedList, recentlyEnded, sessions]);
  const ended = useMemo(() => filterSessions(allEnded, query), [allEnded, query]);
  const endedShown = endedOpen || filtering;
  const listed = useMemo(() => foreground.filter((session) => !session.dismissed), [foreground]);
  const background = useMemo(() => filterSessions(backgroundSessions(sessions), query), [sessions, query]);
  const backgroundShown = backgroundOpen || filtering;
  const endedKey = `${snapshot?.ended_count ?? 0}:${recentlyEnded.map((session) => session.session_id)}`;
  const crossed = useMemo(() => filterSessions(crossedOff(sessions), query), [sessions, query]);
  const cost = useMemo(() => dayCost(sessions, Date.now()), [sessions]);
  const listOrder = [...groups.flatMap((group) => group.sessions), ...background, ...ended];
  const visible = [...groups.flatMap((group) => group.sessions), ...(backgroundShown ? background : []), ...(endedShown ? ended : [])];
  const openSession = findSession(sessions, ended, openId);
  const queue = requestQueue(snapshot?.pending ?? []);
  const keyState = { openSession: openSession ?? null, selectedId, visible, queue, chosenRequestId };
  const { target } = keyFocus(keyState);
  const pendingOf = (sessionId: string) => requestsOf(queue, sessionId);
  const view = historyOpen
    ? { key: 'history', depth: 2 }
    : alertsOpen
    ? { key: 'alerts', depth: 2 }
    : settingsOpen
    ? { key: 'settings', depth: 2 }
    : openSession
      ? { key: `${DETAIL_PREFIX}${openSession.session_id}`, depth: 1 }
      : { key: 'list', depth: 0 };

  useEffect(() => {
    shownView.current = view.key;
    if (view.key !== 'list') setToast(null);
  }, [view.key]);

  useEffect(() => {
    const syncHidden = () => document.documentElement.toggleAttribute('data-hidden', document.hidden);
    syncHidden();
    document.addEventListener('visibilitychange', syncHidden);
    return () => document.removeEventListener('visibilitychange', syncHidden);
  }, []);

  useListMotion(
    content,
    ghosts,
    view.key === 'list'
      ? [
          ...groups.map((group) => `${group.label}:${group.sessions.map((session) => session.session_id)}`),
          `background:${background.map((session) => session.session_id)}`,
          `ended:${ended.map((session) => session.session_id)}`,
          `crossed:${crossed.map((session) => session.session_id)}`,
          queue.map((request) => request.id),
        ].join('|')
      : null,
  );

  const targetSettled = useSettled(target?.id ?? null);

  useLayoutEffect(() => {
    const root = content.current;
    if (!root) return;
    const places = new Map<number, { top: number; at: number }>();
    for (const { id } of queue) {
      const node = document.getElementById(requestId(id));
      if (!node) continue;
      const top = offsetWithin(node, root).y;
      const known = requestPlaces.current.get(id);
      places.set(id, known?.top === top ? known : { top, at: performance.now() });
    }
    requestPlaces.current = places;
  });

  const requestSettled = useCallback((id: number) => {
    const place = requestPlaces.current.get(id);
    return place === undefined || settledSince(place.at);
  }, []);

  useEffect(() => {
    if (!endedShown) return;
    let current = true;
    getEnded().then(
      (list) => current && setEndedList(list),
      (error) => {
        if (current) {
          fail(error);
          setEndedList(recentlyEnded);
        }
      },
    );
    return () => {
      current = false;
    };
  }, [endedShown, endedKey, fail]);

  const firstVisibleId = visible[0]?.session_id ?? null;
  const selectionInList = visible.some((session) => session.session_id === selectedId);
  useEffect(() => {
    if (opened?.focused && !openId && !settingsOpen && !selectionInList) setSelectedId(firstVisibleId);
  }, [opened?.focused, firstVisibleId, openId, settingsOpen, selectionInList]);

  const selectionLost = selectedId !== null && openId === null && !visible.some((session) => session.session_id === selectedId);
  useEffect(() => {
    if (selectionLost) setSelectedId(opened?.focused ? firstVisibleId : null);
  }, [selectionLost, opened?.focused, firstVisibleId]);

  useEffect(() => {
    if (selectedId) document.getElementById(cardId(selectedId))?.scrollIntoView({ block: 'nearest' });
  }, [selectedId]);

  useEffect(() => {
    if (chosenRequestId !== null) document.getElementById(requestId(chosenRequestId))?.scrollIntoView({ block: 'nearest' });
  }, [chosenRequestId]);

  const openDetail = (sessionId: string) => {
    setSelectedId(sessionId);
    opening.current = sessionId;
    return (cachedDetail(sessionId) ? Promise.resolve() : whenLoaded(getDetail(sessionId))).then(() => {
      if (opening.current !== sessionId) return;
      opening.current = null;
      flushSync(() => setOpenId(sessionId));
    });
  };

  const openSettings = () =>
    void (cachedHooksStatus() && cachedAppInfo() && cachedOverlay()
      ? Promise.resolve()
      : whenLoaded(Promise.all([hooksStatus(), appInfo(), getOverlay()]))
    ).then(() =>
      flushSync(() => {
        setAlertsOpen(false);
        setHistoryOpen(false);
        setSettingsOpen(true);
      }),
    );

  const toggleSettings = () => (settingsOpen ? setSettingsOpen(false) : openSettings());

  const toggleAlerts = () => {
    if (alertsOpen) return setAlertsOpen(false);
    void whenLoaded(getAlerts().then(setAlerts)).then(() =>
      flushSync(() => {
        setSettingsOpen(false);
        setHistoryOpen(false);
        setAlertsOpen(true);
      }),
    );
  };

  const toggleHistory = () => {
    if (historyOpen) return setHistoryOpen(false);
    void (cachedHistory() ? Promise.resolve() : whenLoaded(getHistory(HISTORY_LIMIT))).then(() =>
      flushSync(() => {
        setSettingsOpen(false);
        setAlertsOpen(false);
        setHistoryOpen(true);
      }),
    );
  };

  useEffect(() => {
    const subscription = onAlerts(setAlerts);
    return () => void subscription.then((unlisten) => unlisten());
  }, []);

  const closeDetail = () => {
    opening.current = null;
    setOpenId(null);
  };

  const showToast = (next: NonNullable<typeof toast>) => {
    window.clearTimeout(toastTimer.current);
    setToast(next);
    toastTimer.current = window.setTimeout(() => setToast(null), TOAST_MS);
  };

  const crossOff = (sessionId: string) => {
    const session = findSession(sessions, ended, sessionId);
    const index = visible.findIndex((row) => row.session_id === sessionId);
    const neighbour = index === -1 ? null : (visible[index + 1] ?? visible[index - 1] ?? null);
    run(
      dismiss(sessionId).then(() => {
        if (opening.current === sessionId) opening.current = null;
        setSelectedId((selected) => (selected === sessionId ? (neighbour?.session_id ?? null) : selected));
        setOpenId((open) => (open === sessionId ? null : open));
        showToast({
          subject: session ? sessionTitle(session) : sessionId.slice(0, 8),
          message: 'is hidden until its next prompt',
          undoIds: [sessionId],
        });
        if (endedShown) return getEnded().then(setEndedList);
      }),
    );
  };

  const acknowledgeAll = (sessionIds: string[]) => {
    run(
      Promise.all(sessionIds.map((sessionId) => acknowledge(sessionId))).then(() =>
        showToast({ subject: `${sessionIds.length} sessions`, message: 'acknowledged', undoIds: null }),
      ),
    );
  };

  const hideAll = (sessionIds: string[]) =>
    run(
      Promise.all(sessionIds.map((sessionId) => dismiss(sessionId))).then(() => {
        showToast({ subject: `${sessionIds.length} sessions`, message: 'hidden until their next prompt', undoIds: sessionIds });
        if (endedShown) return getEnded().then(setEndedList);
      }),
    );

  const undoToast = (sessionIds: string[]) => {
    window.clearTimeout(toastTimer.current);
    setToast(null);
    run(Promise.all(sessionIds.map((sessionId) => undismiss(sessionId))).then(() => (endedShown ? getEnded().then(setEndedList) : undefined)));
  };

  const undoHide = (sessionId: string) => {
    window.clearTimeout(toastTimer.current);
    setToast(null);
    run(undismiss(sessionId));
  };

  const reportJump = (sessionId: string, { notice, succeeded }: JumpReport) => {
    if (notice) showNotices([{ id: nextJumpNoticeId.current--, sessionId, text: notice }]);
    if (succeeded) run(closePanel());
  };

  const jumpTo = (sessionId: string) => {
    flashRow(sessionId);
    run(jump(sessionId).then((outcome) => reportJump(sessionId, jumpReport(outcome))));
  };

  const rowActions = useRef({ openDetail, jumpTo, crossOff, openSettings, undoHide });
  useLayoutEffect(() => {
    rowActions.current = { openDetail, jumpTo, crossOff, openSettings, undoHide };
  });
  const openRow = useCallback((sessionId: string) => rowActions.current.openDetail(sessionId), []);
  const jumpRow = useCallback((sessionId: string) => rowActions.current.jumpTo(sessionId), []);
  const crossOffRow = useCallback((sessionId: string) => rowActions.current.crossOff(sessionId), []);
  const restoreRow = useCallback((sessionId: string) => rowActions.current.undoHide(sessionId), []);
  const snoozeRow = useCallback((sessionId: string, minutes: number) => run(snooze(sessionId, minutes)), [run]);
  const clearSnoozeRow = useCallback((sessionId: string | null) => run(unsnooze(sessionId)), [run]);

  useEffect(() => {
    const subscription = onSettingsChanged((settings) => settings && setUi(settings));
    return () => void subscription.then((unlisten) => unlisten());
  }, []);

  useEffect(() => {
    const subscription = onOpenSettings(() => rowActions.current.openSettings());
    return () => void subscription.then((unlisten) => unlisten());
  }, []);

  const changeUi = (change: Partial<UiSettings>) =>
    setUiSettings(change).then((saved) => {
      setUi(saved);
      return saved;
    });

  const closeFilter = () => {
    setFilterOpen(false);
    setQuery('');
  };

  const moveSelection = (step: 1 | -1) => {
    const index = visible.findIndex((session) => session.session_id === selectedId);
    const next = visible[index === -1 ? (step === 1 ? 0 : visible.length - 1) : index + step];
    if (!next) return;
    setSelectedId(next.session_id);
    const first = firstRequestOf(queue, next.session_id);
    if (first !== null) setChosenRequestId(first);
  };

  const openFiltered = () => {
    const sessionId = selectionInList ? selectedId : firstVisibleId;
    document.getElementById(FILTER_ID)?.blur();
    if (sessionId) void openDetail(sessionId);
  };

  const focusPrompt = (sessionId: string) =>
    window.setTimeout(() => document.getElementById(promptBoxId(sessionId))?.focus({ preventScroll: !openSession }));

  useEffect(() => {
    onKey.current = (event: KeyboardEvent) => {
      const element = target && document.getElementById(requestId(target.id));
      const { prevent, action } = decideKey(
        {
          key: event.key,
          shift: event.shiftKey,
          ctrl: event.ctrlKey,
          modified: event.ctrlKey || event.altKey || event.metaKey,
          repeat: event.repeat,
          focus: focusKind(event.target),
          inRequest: event.target instanceof Element && event.target.closest('[id^="request-"]') !== null,
          settled: targetSettled(),
          targetView: !element
            ? 'absent'
            : scroller.current &&
                fullyShown(
                  element.getBoundingClientRect(),
                  scroller.current.getBoundingClientRect(),
                  parseFloat(getComputedStyle(scroller.current).scrollPaddingTop) + parseFloat(getComputedStyle(element).scrollMarginTop),
                )
              ? 'shown'
              : 'hidden',
        },
        {
          ...keyState,
          settingsOpen: settingsOpen || alertsOpen || historyOpen,
          opening: opening.current !== null,
          filtering: filterOpen,
          snoozedUntil: snapshot?.snoozed_until_ms ?? null,
          tabs: openSession ? sessionTabs(listOrder, openSession.session_id) : [],
        },
      );
      if (prevent) event.preventDefault();
      switch (action?.type) {
        case 'blur':
          if (event.target instanceof HTMLElement) event.target.blur();
          break;
        case 'close-settings':
          setAlertsOpen(false);
          setHistoryOpen(false);
          setSettingsOpen(false);
          break;
        case 'answer':
          requestKeys.current.get(action.id)?.(action.key);
          break;
        case 'reveal':
          element?.scrollIntoView({ block: 'nearest' });
          break;
        case 'open':
          void openDetail(action.sessionId);
          break;
        case 'prompt':
          void openDetail(action.sessionId).then(() => focusPrompt(action.sessionId));
          break;
        case 'select':
          if (action.requestId !== null) setChosenRequestId(action.requestId);
          if (action.sessionId !== null) setSelectedId(action.sessionId);
          break;
        case 'back':
          closeDetail();
          break;
        case 'close-panel':
          run(closePanel());
          break;
        case 'acknowledge':
          run(acknowledge(action.sessionId));
          break;
        case 'filter':
          setFilterOpen(true);
          setQuery((current) => current + action.text);
          window.setTimeout(() => document.getElementById(FILTER_ID)?.focus());
          break;
        case 'clear-filter':
          closeFilter();
          break;
        case 'snooze':
          run(snooze(action.sessionId, action.minutes));
          break;
        case 'unsnooze':
          run(unsnooze(action.sessionId));
          break;
        case 'jump':
          jumpTo(action.sessionId);
          break;
        case 'hide':
          crossOff(action.sessionId);
          break;
      }
    };
  });

  useEffect(() => {
    const handleKey = (event: KeyboardEvent) => onKey.current?.(event);
    window.addEventListener('keydown', handleKey);
    return () => window.removeEventListener('keydown', handleKey);
  }, []);

  const renderView = (key: string, active: boolean) => {
    const keys = active ? requestKeys.current : null;
    if (key === 'alerts')
      return (
        <AlertsView
          alerts={alerts}
          known={new Set([...sessions, ...ended].map((session) => session.session_id))}
          now={Date.now()}
          onOpen={(sessionId) => {
            setAlertsOpen(false);
            void openDetail(sessionId);
          }}
          onClear={() => run(clearAlerts())}
        />
      );
    if (key === 'history')
      return (
        <HistoryView
          version={snapshot?.ended_count ?? 0}
          canOpen={(sessionId) => findSession(sessions, ended, sessionId) !== undefined}
          onOpen={(sessionId) => {
            setHistoryOpen(false);
            void openDetail(sessionId);
          }}
          run={run}
        />
      );
    if (key === 'settings')
      return (
        <SettingsView
          config={snapshot?.config ?? null}
          ui={ui}
          openParts={settingsParts}
          onToggle={(part) => setSettingsParts((open) => toggleOpen(open, part))}
          onChangeUi={changeUi}
        />
      );
    if (key.startsWith(DETAIL_PREFIX)) {
      const session = findSession(sessions, ended, key.slice(DETAIL_PREFIX.length));
      return (
        session && (
          <SessionView
            session={session}
            tabs={sessionTabs(listOrder, session.session_id)}
            pending={pendingOf(session.session_id)}
            notices={notices.filter((notice) => notice.sessionId === session.session_id)}
            currentId={keyTarget(queue, chosenRequestId, session.session_id)?.id ?? null}
            queueSize={pendingOf(session.session_id).length}
            keys={keys}
            globalSnoozedUntil={snapshot?.snoozed_until_ms ?? null}
            moreOpen={moreOpen.includes(session.session_id)}
            onToggleMore={() => setMoreOpen((open) => toggleOpen(open, session.session_id))}
            onBack={closeDetail}
            onSwitch={openDetail}
            onJump={() => jumpTo(session.session_id)}
            onCrossOff={() => crossOff(session.session_id)}
            onJumpReport={(report) => reportJump(session.session_id, report)}
            run={run}
          />
        )
      );
    }
    const renderRow = (session: Session, crossedOffRow: boolean) => (
      <SessionRow
        key={session.session_id}
        session={session}
        pending={pendingOf(session.session_id)}
        notices={notices.filter((notice) => notice.sessionId === session.session_id)}
        currentId={target?.id ?? null}
        queueSize={queue.length}
        keys={crossedOffRow ? null : keys}
        selected={session.session_id === selectedId}
        crossedOff={crossedOffRow}
        query={query}
        globalSnoozedUntil={snapshot?.snoozed_until_ms ?? null}
        onOpen={openRow}
        onJump={jumpRow}
        onCrossOff={crossOffRow}
        onRestore={restoreRow}
        onSnooze={snoozeRow}
        onClearSnooze={clearSnoozeRow}
      />
    );
    return (
      <>
        <FilterField
          open={filterOpen}
          query={query}
          matches={groups.reduce((count, group) => count + group.sessions.length, background.length + ended.length + crossed.length)}
          onChange={setQuery}
          onClose={closeFilter}
          onMove={moveSelection}
          onSubmit={openFiltered}
        />
        {snapshot === null && <EmptyState title="Not connected to Beacon" detail="Sessions appear here once Beacon's background service is running." />}
        {snapshot?.sessions.length === 0 && (
          <EmptyState title="No sessions yet" detail="Connect an app to see its sessions here.">
            <OutlineButton
              onClick={() => {
                setSettingsParts((parts) => parts.includes('hooks') ? parts : [...parts, 'hooks']);
                openSettings();
              }}
            >
              Session integrations
            </OutlineButton>
          </EmptyState>
        )}
        {filtering && groups.length === 0 && background.length === 0 && ended.length === 0 && crossed.length === 0 && snapshot && snapshot.sessions.length > 0 && (
          <EmptyState title="No matching sessions" detail={`Nothing matches "${query.trim()}".`}>
            <OutlineButton onClick={closeFilter}>Clear filter</OutlineButton>
          </EmptyState>
        )}
        <SessionList
          groups={groups}
          background={background}
          backgroundOpen={backgroundShown}
          onToggleBackground={() => setBackgroundOpen((open) => !open)}
          ended={ended}
          endedCount={snapshot?.ended_count ?? 0}
          crossed={crossed}
          endedOpen={endedShown}
          endedLoading={endedList === null}
          crossedOpen={crossedOpen || filtering}
          filtering={filtering}
          waiting={new Set(queue.map((request) => request.session_id))}
          onAcknowledgeAll={acknowledgeAll}
          onHideAll={hideAll}
          onToggleEnded={() => setEndedOpen((open) => !open)}
          onToggleCrossed={() => setCrossedOpen(!crossedOpen)}
          renderRow={(session) => renderRow(session, false)}
          renderCrossedRow={(session) => renderRow(session, true)}
        />
      </>
    );
  };

  const offset = entryOffset(opened?.edge ?? null);

  return (
    <PanelFit value={fit}>
      <section
        ref={panel}
        style={{ '--enter-x': `${offset.x}px`, '--enter-y': `${offset.y}px` } as CSSProperties}
        className={`flex h-screen flex-col overflow-hidden rounded-panel border border-line bg-paper font-sans text-body text-ink shadow-[inset_0_1px_0_var(--color-sheen)] ${opened === null ? 'opacity-0' : closing ? 'animate-panel-out' : 'animate-panel-in'}`}
      >
        <Header
          sessions={listed}
          accountUsage={snapshot?.account_usage ?? null}
          cost={cost}
          snoozedUntil={snapshot?.snoozed_until_ms ?? null}
          queue={target && queue.length > 1 ? { position: queue.indexOf(target) + 1, total: queue.length } : null}
          soundsEnabled={ui.sounds_enabled}
          settingsOpen={settingsOpen}
          alertsOpen={alertsOpen}
          historyOpen={historyOpen}
          pinned={opened?.mode === 'pinned'}
          onUnpin={() => run(closePanel())}
          onToggleSounds={() => run(changeUi({ sounds_enabled: !ui.sounds_enabled }))}
          onToggleSettings={toggleSettings}
          onToggleAlerts={toggleAlerts}
          onToggleHistory={toggleHistory}
          run={run}
        />
        <p aria-live="polite" className="sr-only">
          {arrival && <span key={arrival.id}>{arrival.text}</span>}
        </p>
        <div ref={scrollArea} className="scroll-area relative flex min-h-0 flex-1 flex-col">
          <div ref={scroller} className="scroll-list min-h-0 flex-1 scroll-py-4 overflow-x-hidden overflow-y-auto">
            <div ref={content} className="relative">
              {failure && (
                <p className="origin-top animate-appear border-b border-line-soft px-4 py-2 text-secondary text-danger [overflow-wrap:anywhere]">
                  {failure}
                </p>
              )}
              <RequestGate value={requestSettled}>
                <ViewStack key={viewReset} view={view} scroller={scroller} render={renderView} />
              </RequestGate>
              {toast && (
                <div
                  role="status"
                  onPointerEnter={() => window.clearTimeout(toastTimer.current)}
                  onPointerLeave={() => (toastTimer.current = window.setTimeout(() => setToast(null), TOAST_MS))}
                  className="sticky bottom-3 z-30 mx-3 mt-2 mb-3 flex origin-bottom animate-appear items-center gap-3 rounded-popover border border-line bg-raised py-2 pr-3 pl-3.5 text-secondary shadow-popover"
                >
                  <p className="line-clamp-2 min-w-0 flex-1 text-muted">
                    <span className="text-ink">{toast.subject}</span> {toast.message}
                  </p>
                  {toast.undoIds && <TextButton onClick={() => undoToast(toast.undoIds!)}>Undo</TextButton>}
                </div>
              )}
              <div ref={ghosts} inert aria-hidden="true" className="pointer-events-none absolute inset-0" />
            </div>
          </div>
          <div aria-hidden="true" className="scroll-thumb" />
        </div>
      </section>
    </PanelFit>
  );
}
