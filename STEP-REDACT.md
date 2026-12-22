# Diagnostics export

On 2026-12-22 the maintainer approved removing the parts of paths and addresses that the reference left visible.
Both exporters find matches in the original line and merge overlapping ranges before writing replacements.
A quoted path ends at its closing quote. An ambiguous unquoted path can take the rest of the line with it.
A colon followed by whitespace still introduces a readable error message. Rust uses the same case rules as
the Python exporter for Windows user names. Conversation and record aliases still use the bundle's own key.

## Changelog

Diagnostics files could leave parts of paths with spaces, Windows user names with different capitalization and email addresses with apostrophes visible, and now remove all three in full.

이전에는 진단 파일에 공백이 있는 경로, 대소문자가 다르게 쓰인 Windows 사용자 이름, 작은따옴표가 들어간 이메일 주소의 일부가 남을 수 있었지만 이제는 모두 지웁니다.
