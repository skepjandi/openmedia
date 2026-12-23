import type { ReactNode } from "react";

function Icon({ children, size = 20 }: { children: ReactNode; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export const BackIcon = () => (
  <Icon>
    <path d="M15 5l-7 7 7 7" />
  </Icon>
);

export const ChevronLeftIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <path d="M15 5l-7 7 7 7" />
  </Icon>
);

export const ChevronRightIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <path d="M9 5l7 7-7 7" />
  </Icon>
);

export const ForwardIcon = () => (
  <Icon>
    <path d="M9 5l7 7-7 7" />
  </Icon>
);

export const ReloadIcon = () => (
  <Icon>
    <path d="M20 12a8 8 0 1 1-2.6-5.9M20 4v5h-5" />
  </Icon>
);

export const CloseIcon = () => (
  <Icon>
    <path d="M6 6l12 12M18 6L6 18" />
  </Icon>
);

export const InfoIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <circle cx="12" cy="12" r="9" />
    <path d="M12 11v5" />
    <path d="M12 8h.01" />
  </Icon>
);

export const CheckIcon = () => (
  <Icon>
    <path d="M5 12.5l4.5 4.5L19 7.5" />
  </Icon>
);

export const FilterIcon = () => (
  <Icon>
    <path d="M4 7h9M17 7h3M4 17h3M11 17h9" />
    <circle cx="15" cy="7" r="2" />
    <circle cx="9" cy="17" r="2" />
  </Icon>
);

export const ArrowIcon = () => (
  <Icon>
    <path d="M5 12h14M13 6l6 6-6 6" />
  </Icon>
);

export const BookmarkIcon = ({ filled = false, size }: { filled?: boolean; size?: number }) => (
  <Icon size={size}>
    <path
      d="M7 4.5h10a1 1 0 0 1 1 1V20l-6-4-6 4V5.5a1 1 0 0 1 1-1z"
      fill={filled ? "currentColor" : "none"}
    />
  </Icon>
);

export const BookmarkPlusIcon = () => (
  <Icon>
    <path d="M14 4.5H7a1 1 0 0 0-1 1V20l6-4 6 4v-8" />
    <path d="M18 3v6M15 6h6" />
  </Icon>
);

export const PlusIcon = () => (
  <Icon>
    <path d="M12 5v14M5 12h14" />
  </Icon>
);

export const UpIcon = () => (
  <Icon>
    <path d="M6 14l6-6 6 6" />
  </Icon>
);

export const DownIcon = () => (
  <Icon>
    <path d="M6 10l6 6 6-6" />
  </Icon>
);

export const SlidersIcon = () => (
  <Icon>
    <path d="M4 7h9M17 7h3M4 12h3M11 12h9M4 17h11M19 17h1" />
    <circle cx="15" cy="7" r="2" />
    <circle cx="9" cy="12" r="2" />
    <circle cx="17" cy="17" r="2" />
  </Icon>
);

export const HistoryIcon = () => (
  <Icon>
    <path d="M4 12a8 8 0 1 0 2.6-5.9M4 4v5h5" />
    <path d="M12 8v4.5l3 1.8" />
  </Icon>
);

export const ChatsIcon = () => (
  <Icon>
    <path d="M5 5h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-7l-4.5 3.5V17H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z" />
    <path d="M8 10h8M8 13h5" />
  </Icon>
);

export const TabsIcon = () => (
  <Icon>
    <rect x="3.5" y="8" width="13" height="11" rx="2.2" />
    <path d="M7.5 8V6.2A2.2 2.2 0 0 1 9.7 4h8.1A2.2 2.2 0 0 1 20 6.2v7.1a2.2 2.2 0 0 1-2.2 2.2H16.5" />
  </Icon>
);

export const TilesIcon = () => (
  <Icon>
    <rect x="3.5" y="4.5" width="17" height="15" rx="2.2" />
    <path d="M12 4.5v15M12 12h8.5" />
  </Icon>
);

export const FolderIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <path d="M3.5 7.5A2 2 0 0 1 5.5 5.5h3.6l2 2.2h7.4a2 2 0 0 1 2 2v7.8a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" />
  </Icon>
);

export const StarIcon = ({ filled = false }: { filled?: boolean }) => (
  <Icon>
    <path
      d="M12 3.8l2.5 5.2 5.7.8-4.1 4 1 5.7L12 16.8l-5.1 2.7 1-5.7-4.1-4 5.7-.8z"
      fill={filled ? "currentColor" : "none"}
    />
  </Icon>
);

export const StatsIcon = () => (
  <Icon>
    <path d="M5 20V12M12 20V5M19 20v-5" />
  </Icon>
);

/** A hat and glasses. Active fills the lenses, so the on state reads without color. */
export const IncognitoIcon = ({ active = false, size }: { active?: boolean; size?: number }) => (
  <Icon size={size}>
    <path d="M3 11h18M6 11l1.6-5.3a1 1 0 0 1 1-.7h6.8a1 1 0 0 1 1 .7L18 11" />
    <circle cx="8" cy="16.5" r="2.5" fill={active ? "currentColor" : "none"} />
    <circle cx="16" cy="16.5" r="2.5" fill={active ? "currentColor" : "none"} />
    <path d="M10.5 16.5h3" />
  </Icon>
);

/** A play button over a seek bar. Off draws a slash through it, so the state reads without color. */
export const VideoControlsIcon = ({ on = true }: { on?: boolean }) => (
  <Icon>
    <path d="M9 4.5v9l7-4.5-7-4.5z" fill={on ? "currentColor" : "none"} />
    <path d="M4 18.5h16" />
    {!on && <path d="M4 4l16 16" />}
  </Icon>
);

/** Dark mode: a crescent moon, filled while dark mode is on. */
export const MoonIcon = ({ on = true }: { on?: boolean }) => (
  <Icon>
    <path d="M20 14.5A8 8 0 0 1 9.5 4a8 8 0 1 0 10.5 10.5z" fill={on ? "currentColor" : "none"} />
  </Icon>
);

/** Color picker: an eyedropper. */
export const ColorPickerIcon = () => (
  <Icon>
    <path d="M14.5 5.5l4 4" />
    <path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L9 17l-4 1 1-4L16.5 3.5z" />
  </Icon>
);

/** Reference overlay: a picture in a frame, with a mountain and a sun. */
export const ReferenceIcon = () => (
  <Icon>
    <rect x="3.5" y="4.5" width="17" height="15" rx="2" />
    <path d="M3.5 15l5-5 4 4 2-2 6 6" />
    <circle cx="15" cy="9" r="1.5" />
  </Icon>
);

/** Downloads: an arrow into a tray. */
export const DownloadIcon = () => (
  <Icon>
    <path d="M12 4v11" />
    <path d="M7.5 10.5L12 15l4.5-4.5" />
    <path d="M5 19h14" />
  </Icon>
);

/** Technology detector: code brackets over a magnifier-free page outline. */
export const TechIcon = () => (
  <Icon>
    <path d="M8 7l-5 5 5 5" />
    <path d="M16 7l5 5-5 5" />
    <path d="M13.5 5l-3 14" />
  </Icon>
);

/** Collectors: a dashboard of three rising bars over a baseline. */
export const CollectorsIcon = () => (
  <Icon>
    <path d="M4 20h16" />
    <path d="M7 20v-6" />
    <path d="M12 20V8" />
    <path d="M17 20v-9" />
    <path d="M6 7l4-3 3 2 5-3" />
  </Icon>
);

/** Pro: a crown. Marks what the paywall unlocks. */
export const ProIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <path d="M3 7l4.5 4.5L12 5l4.5 6.5L21 7l-1.5 11h-15L3 7z" />
  </Icon>
);

/** Face ID: the corner brackets, eyes, nose and smile of Apple's glyph. */
export const FaceIdIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <path d="M8 3H6a3 3 0 0 0-3 3v2" />
    <path d="M16 3h2a3 3 0 0 1 3 3v2" />
    <path d="M8 21H6a3 3 0 0 1-3-3v-2" />
    <path d="M16 21h2a3 3 0 0 0 3-3v-2" />
    <path d="M9 9.5v1.5" />
    <path d="M15 9.5v1.5" />
    <path d="M12 9.5v3.5h-1" />
    <path d="M9 16c.8.9 1.8 1.4 3 1.4s2.2-.5 3-1.4" />
  </Icon>
);

/** Touch ID or another fingerprint check. */
export const FingerprintIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <path d="M12 10a2 2 0 0 0-2 2c0 1.02-.1 2.51-.26 4" />
    <path d="M14 13.12c0 2.38 0 6.38-1 8.88" />
    <path d="M17.29 21.02c.12-.6.43-2.3.5-3.02" />
    <path d="M2 12a10 10 0 0 1 18-6" />
    <path d="M5 19.5C5.5 18 6 15 6 12a6 6 0 0 1 .34-2" />
    <path d="M8.65 22c.21-.66.45-1.32.57-2" />
    <path d="M9 6.8a6 6 0 0 1 9 5.2v2" />
    <path d="M21.8 16c.2-2 .131-5.354 0-6" />
  </Icon>
);

export const SearchIcon = () => (
  <Icon>
    <circle cx="11" cy="11" r="6" />
    <path d="M20 20l-4.2-4.2" />
  </Icon>
);

export const ShareIcon = () => (
  <Icon>
    <path d="M12 15V4" />
    <path d="M8 8l4-4 4 4" />
    <path d="M6 12H5a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-6a1 1 0 0 0-1-1h-1" />
  </Icon>
);

export const DesktopIcon = () => (
  <Icon>
    <rect x="3" y="4" width="18" height="12" rx="2" />
    <path d="M9 20h6M12 16v4" />
  </Icon>
);

export const MobileIcon = () => (
  <Icon>
    <rect x="7" y="3" width="10" height="18" rx="2" />
    <path d="M11 18h2" />
  </Icon>
);

/** A dashed box with a pointer: pick an element on the page. */
export const PickElementIcon = () => (
  <Icon>
    <path
      d="M4 9V6a2 2 0 012-2h3M15 4h3a2 2 0 012 2v3M4 15v3a2 2 0 002 2h3"
      strokeDasharray="2 2.4"
    />
    <path d="M11 11l8 3-3.4 1.6L14 19z" />
  </Icon>
);

export const TrashIcon = () => (
  <Icon>
    <path d="M4 7h16" />
    <path d="M9 7V4h6v3" />
    <path d="M6 7l1 13h10l1-13" />
  </Icon>
);

export const KeyIcon = () => (
  <Icon>
    <circle cx="8" cy="15" r="4" />
    <path d="M11 12l8-8M16 7l3 3" />
  </Icon>
);

export const GlobeIcon = () => (
  <Icon>
    <circle cx="12" cy="12" r="8.5" />
    <path d="M3.5 12h17M12 3.5c2.4 2.5 3.6 5.3 3.6 8.5s-1.2 6-3.6 8.5c-2.4-2.5-3.6-5.3-3.6-8.5S9.6 6 12 3.5z" />
  </Icon>
);

export const ToggleIcon = () => (
  <Icon>
    <rect x="3" y="7.5" width="18" height="9" rx="4.5" />
    <circle cx="16.5" cy="12" r="2.2" />
  </Icon>
);

export const SparkIcon = () => (
  <Icon>
    <path d="M11 4l1.9 5.1L18 11l-5.1 1.9L11 18l-1.9-5.1L4 11l5.1-1.9z" />
    <path d="M18.5 15.5l.7 1.8 1.8.7-1.8.7-.7 1.8-.7-1.8-1.8-.7 1.8-.7z" />
  </Icon>
);

export const DatabaseIcon = () => (
  <Icon>
    <ellipse cx="12" cy="6.5" rx="7" ry="2.8" />
    <path d="M5 6.5v11c0 1.5 3.1 2.8 7 2.8s7-1.3 7-2.8v-11M5 12c0 1.5 3.1 2.8 7 2.8s7-1.3 7-2.8" />
  </Icon>
);

export const SpeakerIcon = ({ size }: { size?: number }) => (
  <Icon size={size}>
    <path d="M4 9.5v5h3.5L12 18.5v-13L7.5 9.5H4Z" />
    <path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a7.5 7.5 0 0 1 0 11" />
  </Icon>
);

export const ReaderIcon = () => (
  <Icon>
    <rect x="5" y="3.5" width="14" height="17" rx="2" />
    <path d="M8.5 8.5h7M8.5 12h7M8.5 15.5h4" />
  </Icon>
);

export const SaveOfflineIcon = () => (
  <Icon>
    <path d="M7 3.5h6.5L18 8v12.5H7z" />
    <path d="M12.5 11v5.5M10 14l2.5 2.5L15 14" />
  </Icon>
);

export const SavedPagesIcon = () => (
  <Icon>
    <rect x="4" y="8" width="12" height="12" rx="2" />
    <path d="M8 4.5h9.5A2.5 2.5 0 0 1 20 7v9" />
  </Icon>
);

export const SnippetsIcon = () => (
  <Icon>
    <path d="M4 7h16M4 12h10M4 17h6" />
    <path d="M17 14v6" />
  </Icon>
);

export const QrIcon = () => (
  <Icon>
    <rect x="4" y="4" width="6" height="6" rx="1" />
    <rect x="14" y="4" width="6" height="6" rx="1" />
    <rect x="4" y="14" width="6" height="6" rx="1" />
    <path d="M14 14h2.5v2.5H14zM19 14h1M14 19.5h1M17.5 18.5H20V20" />
  </Icon>
);

export const RewriteIcon = () => (
  <Icon>
    <path d="M4.5 19.5l1-4L16 5l3 3L8.5 18.5z" />
    <path d="M14 7l3 3" />
  </Icon>
);

export const TranslateIcon = () => (
  <Icon>
    <path d="M4 6h9M8.5 4v2M6 6c.6 3 2.4 5.2 5 6.5M11 6c-.6 3-2.6 5.4-6 7" />
    <path d="M12 20l4-9 4 9M13.4 17h5.2" />
  </Icon>
);

export const ImageIcon = () => (
  <Icon>
    <rect x="4" y="5" width="16" height="14" rx="2" />
    <circle cx="9" cy="10" r="1.5" />
    <path d="M4 17l5-4 4 3 3-2 4 3" />
  </Icon>
);

export const FullPageImageIcon = () => (
  <Icon>
    <rect x="7" y="3" width="10" height="18" rx="2" />
    <path d="M10 9l2-2 2 2M10 15l2 2 2-2" />
  </Icon>
);

export const IdentityIcon = () => (
  <Icon>
    <rect x="3" y="5" width="18" height="14" rx="2" />
    <circle cx="9" cy="11" r="2" />
    <path d="M6 16c.5-1.6 1.7-2.4 3-2.4s2.5.8 3 2.4M14.5 10h4M14.5 14h3" />
  </Icon>
);

export const MoreIcon = () => (
  <Icon>
    <circle cx="6" cy="12" r="1.3" />
    <circle cx="12" cy="12" r="1.3" />
    <circle cx="18" cy="12" r="1.3" />
  </Icon>
);

/** A thumb up for a like; `down` turns it over for a dislike. */
export const ThumbIcon = ({ down = false }: { down?: boolean }) => (
  <Icon>
    <g transform={down ? "matrix(1 0 0 -1 0 24)" : undefined}>
      <path d="M4 11h3v9H4z" />
      <path d="M7 11l4-7a2 2 0 0 1 2 2v4h5a2 2 0 0 1 2 2.3l-1 6a2 2 0 0 1-2 1.7H7" />
    </g>
  </Icon>
);

export const PrintIcon = () => (
  <Icon>
    <path d="M7 9V4h10v5" />
    <rect x="4" y="9" width="16" height="8" rx="2" />
    <path d="M7 14h10v6H7z" />
  </Icon>
);
