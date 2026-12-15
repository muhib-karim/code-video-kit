// code-video-kit public API.

// Titles
export * from './components/TitleCard';
export * from './components/KineticTitle';
export * from './components/SectionHeader';
export * from './components/EndCard';
export * from './components/LowerThird';
export * from './components/CalloutBadge';

// Code
export * from './components/CodeBlock';
export * from './components/CodeTyping';
export * from './components/CodeDiffReveal';
export * from './components/CodeHighlightSteps';
export * from './components/TerminalSession';
export * from './components/FileTree';
export * from './components/CommitLog';

// Captions
export * from './components/WordCaptions';
export * from './components/KaraokeCaption';
export * from './components/SubtitleBar';

// Data
export * from './components/BarChartRace';
export * from './components/BenchmarkBars';
export * from './components/LineChartReveal';
export * from './components/StatCounter';
export * from './components/ComparisonTable';
export * from './components/Leaderboard';
export * from './components/ProgressRing';
export * from './components/Timeline';

// Transitions & layout
export * from './components/SplitScreen';
export * from './components/SlideTransition';
export * from './components/WipeTransition';
export * from './components/ZoomFocus';
export * from './components/SpotlightMask';
export * from './components/GridShowcase';
export * from './components/DeviceFrame';
export * from './components/BrowserFrame';
export * from './components/LogoReveal';
export * from './components/QRCard';

// Theme tokens
export * from './theme';

// Pure helpers (no React, no Remotion)
export * from './lib/tokenizer';
export * from './lib/captions';
export * from './lib/barRace';
export * from './lib/chart';
export * from './lib/math';
export * from './lib/ranges';
export * from './lib/diff';
export * from './lib/fileTree';
export * from './lib/qr';
export { getAccelBackend, initWasm, isWasmActive, refreshAccelBackend, type AccelBackend } from './lib/wasmBridge';

// Registry of every component with composition settings
export * from './registry';
