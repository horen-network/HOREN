#![forbid(unsafe_code)]

//! Bounded length-delimited transport codec for HOREN sync frames.
//!
//! The inner bytes are the canonical HOREN Frame encoding. This codec adds
//! only a four-byte little-endian transport length and never interprets a
//! request as validated chain data.

use futures::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use libp2p::{
    request_response,
    swarm::StreamProtocol,
};
use std::io;

use crate::{FRAME_HEADER_LEN, MAX_FRAME_PAYLOAD_BYTES};

/// Maximum encoded HOREN frame accepted on a sync substream.
pub const MAX_SYNC_FRAME_BYTES: usize = FRAME_HEADER_LEN + MAX_FRAME_PAYLOAD_BYTES;

#[derive(Clone, Copy, Debug, Default)]
pub struct HorenSyncCodec;

async fn read_frame<T>(io: &mut T) -> io::Result<Vec<u8>>
where
    T: AsyncRead + Unpin + Send,
{
    let mut length = [0u8; 4];
    io.read_exact(&mut length).await?;
    let length = u32::from_le_bytes(length) as usize;
    if !(FRAME_HEADER_LEN..=MAX_SYNC_FRAME_BYTES).contains(&length) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "HOREN sync frame length is outside the configured bound",
        ));
    }

    let mut frame = vec![0u8; length];
    io.read_exact(&mut frame).await?;
    let mut trailing = [0u8; 1];
    if io.read(&mut trailing).await? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "trailing bytes after HOREN sync frame",
        ));
    }
    Ok(frame)
}

async fn write_frame<T>(io: &mut T, frame: Vec<u8>) -> io::Result<()>
where
    T: AsyncWrite + Unpin + Send,
{
    if !(FRAME_HEADER_LEN..=MAX_SYNC_FRAME_BYTES).contains(&frame.len()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "HOREN sync frame length is outside the configured bound",
        ));
    }
    let length = u32::try_from(frame.len()).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "HOREN sync frame length overflow")
    })?;
    io.write_all(&length.to_le_bytes()).await?;
    io.write_all(&frame).await?;
    io.flush().await
}

#[async_trait::async_trait]
impl request_response::Codec for HorenSyncCodec {
    type Protocol = StreamProtocol;
    type Request = Vec<u8>;
    type Response = Vec<u8>;

    async fn read_request<T>(
        &mut self,
        _: &Self::Protocol,
        io: &mut T,
    ) -> io::Result<Self::Request>
    where
        T: AsyncRead + Unpin + Send,
    {
        read_frame(io).await
    }

    async fn read_response<T>(
        &mut self,
        _: &Self::Protocol,
        io: &mut T,
    ) -> io::Result<Self::Response>
    where
        T: AsyncRead + Unpin + Send,
    {
        read_frame(io).await
    }

    async fn write_request<T>(
        &mut self,
        _: &Self::Protocol,
        io: &mut T,
        request: Self::Request,
    ) -> io::Result<()>
    where
        T: AsyncWrite + Unpin + Send,
    {
        write_frame(io, request).await
    }

    async fn write_response<T>(
        &mut self,
        _: &Self::Protocol,
        io: &mut T,
        response: Self::Response,
    ) -> io::Result<()>
    where
        T: AsyncWrite + Unpin + Send,
    {
        write_frame(io, response).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::io::Cursor;

    #[test]
    fn frame_length_bound_includes_transport_header() {
        assert_eq!(MAX_SYNC_FRAME_BYTES, FRAME_HEADER_LEN + MAX_FRAME_PAYLOAD_BYTES);
        assert!(MAX_SYNC_FRAME_BYTES <= u32::MAX as usize);
    }

    #[test]
    fn codec_round_trips_one_bounded_frame() {
        futures::executor::block_on(async {
            let expected = vec![0x5a; FRAME_HEADER_LEN + 17];
            let mut output = Cursor::new(Vec::new());
            write_frame(&mut output, expected.clone()).await.unwrap();

            let mut input = Cursor::new(output.into_inner());
            let actual = read_frame(&mut input).await.unwrap();
            assert_eq!(actual, expected);
        });
    }

    #[test]
    fn codec_rejects_oversized_length_before_allocation() {
        futures::executor::block_on(async {
            let mut input = Cursor::new((u32::MAX).to_le_bytes().to_vec());
            let error = read_frame(&mut input).await.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        });
    }

    #[test]
    fn codec_rejects_trailing_bytes_after_frame() {
        futures::executor::block_on(async {
            let mut bytes = (FRAME_HEADER_LEN as u32).to_le_bytes().to_vec();
            bytes.extend_from_slice(&vec![0; FRAME_HEADER_LEN]);
            bytes.push(1);
            let mut input = Cursor::new(bytes);
            let error = read_frame(&mut input).await.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        });
    }

    #[test]
    fn codec_rejects_truncated_frame() {
        futures::executor::block_on(async {
            let mut bytes = (40u32).to_le_bytes().to_vec();
            bytes.extend_from_slice(&[0; 8]);
            let mut input = Cursor::new(bytes);
            let error = read_frame(&mut input).await.unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
        });
    }
}
